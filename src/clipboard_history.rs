pub const CLIPBOARD_HISTORY_MAX: usize = 20;

/// Push `text` to the front. Skip if empty. If front already equals `text`, do nothing.
/// Truncate to CLIPBOARD_HISTORY_MAX. Newest at index 0.
pub fn push_clipboard_history(history: &mut Vec<String>, text: String) {
    if text.is_empty() {
        return;
    }

    if let Some(front) = history.first() {
        if front == &text {
            return;
        }
    }

    history.insert(0, text);
    if history.len() > CLIPBOARD_HISTORY_MAX {
        history.truncate(CLIPBOARD_HISTORY_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_ignored() {
        let mut history = vec![];
        push_clipboard_history(&mut history, String::new());
        assert_eq!(history.len(), 0);
    }

    #[test]
    fn newest_first_order() {
        let mut history = vec![];
        push_clipboard_history(&mut history, "first".to_string());
        push_clipboard_history(&mut history, "second".to_string());
        push_clipboard_history(&mut history, "third".to_string());
        assert_eq!(history[0], "third");
        assert_eq!(history[1], "second");
        assert_eq!(history[2], "first");
    }

    #[test]
    fn consecutive_duplicate_skipped() {
        let mut history = vec![];
        push_clipboard_history(&mut history, "first".to_string());
        push_clipboard_history(&mut history, "second".to_string());
        push_clipboard_history(&mut history, "second".to_string());
        assert_eq!(history.len(), 2);
        assert_eq!(history[0], "second");
        assert_eq!(history[1], "first");
    }

    #[test]
    fn cap_at_max() {
        let mut history = vec![];
        for i in 0..25 {
            push_clipboard_history(&mut history, format!("item_{}", i));
        }
        assert_eq!(history.len(), CLIPBOARD_HISTORY_MAX);
        assert_eq!(history[0], "item_24");
        assert_eq!(history[19], "item_5");
    }
}
