use crate::model::{Outbound, RoomData};
use engine::MediaKind;
use telegram::{
    AnswerCallbackQueryRequest, DeleteMessageRequest, EditMessageTextRequest, InlineKeyboardMarkup,
    SendAnimationRequest, SendMessageRequest, SendStickerRequest, TelegramClient, TelegramError,
};

/// Outcome of a Telegram API failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureDisposition {
    Retry { retry_after: Option<i64> },
    Drop,
}

/// Telegram 429 and 5xx responses are transient. Malformed requests, blocked
/// bots, and invalid callback queries will never succeed and should not block
/// the outbox forever.
pub fn failure_disposition(error: &TelegramError) -> FailureDisposition {
    match error {
        TelegramError::Api(api) if api.code == 429 || api.code >= 500 => {
            FailureDisposition::Retry {
                retry_after: api.retry_after,
            }
        }
        TelegramError::Api(_) => FailureDisposition::Drop,
        TelegramError::Transport(_) | TelegramError::Decode(_) => {
            FailureDisposition::Retry { retry_after: None }
        }
    }
}

pub fn build_send_message(
    chat_id: i64,
    text: &str,
    markup: Option<&InlineKeyboardMarkup>,
    disable_notification: bool,
) -> SendMessageRequest {
    let mut request = SendMessageRequest::new(chat_id, text.to_owned()).html();
    if let Some(markup) = markup {
        request = request.reply_markup(markup.clone());
    }
    if disable_notification {
        request = request.disable_notification(true);
    }
    request
}

pub async fn execute_outbound<C: TelegramClient>(
    client: &C,
    outbound: &Outbound,
) -> Result<(), TelegramError> {
    match outbound {
        Outbound::SendMessage {
            chat_id,
            text,
            markup,
            disable_notification,
        } => {
            let request =
                build_send_message(*chat_id, text, markup.as_ref(), *disable_notification);
            client.send_message(request).await.map(|_| ())
        }
        Outbound::AnswerCallback {
            callback_id,
            text,
            alert,
        } => {
            let mut request = AnswerCallbackQueryRequest::new(callback_id.clone());
            if let Some(text) = text {
                request = request.text(text.clone());
            }
            if *alert {
                request = request.show_alert(true);
            }
            client.answer_callback_query(request).await
        }
        Outbound::DeleteMessage {
            chat_id,
            message_id,
        } => {
            let request = DeleteMessageRequest::new(*chat_id, *message_id);
            client.delete_message(request).await
        }
        Outbound::EditMessage {
            chat_id,
            message_id,
            text,
            markup,
        } => {
            let mut request =
                EditMessageTextRequest::new(*chat_id, *message_id, text.clone()).html();
            if let Some(markup) = markup {
                request = request.reply_markup(markup.clone());
            }
            client.edit_message_text(request).await
        }
        Outbound::SendMedia {
            chat_id,
            file_id,
            kind,
        } => match kind {
            MediaKind::Animation => {
                let request = SendAnimationRequest::new(*chat_id, file_id.clone());
                client.send_animation(request).await.map(|_| ())
            }
            MediaKind::Sticker => {
                let request = SendStickerRequest::new(*chat_id, file_id.clone());
                client.send_sticker(request).await.map(|_| ())
            }
        },
    }
}

/// Deliver at most `budget` queued Telegram calls in FIFO order.
///
/// If the budget runs out, the rest stays queued and the caller must persist
/// the room and schedule the alarm returned by [`RoomData::next_alarm_at`].
pub async fn drain_outbox<C: TelegramClient>(
    client: &C,
    data: &mut RoomData,
    now: i64,
    budget: usize,
) -> usize {
    let mut attempts = 0;
    while attempts < budget && data.outbox_ready(now) {
        let Some(entry) = data.outbox.front() else {
            break;
        };
        let outbound = entry.outbound.clone();
        attempts += 1;
        match execute_outbound(client, &outbound).await {
            Ok(()) => data.mark_outbox_sent(),
            Err(error) => match failure_disposition(&error) {
                FailureDisposition::Retry { retry_after } => {
                    data.mark_outbox_failure(now, retry_after);
                    break;
                }
                FailureDisposition::Drop => data.drop_failed_outbox_item(),
            },
        }
    }

    if !data.outbox.is_empty() && data.outbox_retry_at.is_none() {
        data.defer_outbox(now);
    }
    attempts
}
