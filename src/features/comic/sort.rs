use std::cmp::Ordering;

/// Compares two strings using natural/alphanumeric sort order.
///
/// Numbers are compared by their numerical value rather than ASCII value,
/// so "page2.jpg" comes before "page10.jpg". Non-number segments are compared
/// case-insensitively.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut a_chars = a.chars().peekable();
    let mut b_chars = b.chars().peekable();

    while let (Some(&ca), Some(&cb)) = (a_chars.peek(), b_chars.peek()) {
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            // Both start with digits: consume full numeric chunks
            let mut num_a_str = String::new();
            while let Some(&c) = a_chars.peek() {
                if c.is_ascii_digit() {
                    num_a_str.push(c);
                    a_chars.next();
                } else {
                    break;
                }
            }

            let mut num_b_str = String::new();
            while let Some(&c) = b_chars.peek() {
                if c.is_ascii_digit() {
                    num_b_str.push(c);
                    b_chars.next();
                } else {
                    break;
                }
            }

            // Strip leading zeros for numeric comparison
            let trimmed_a = num_a_str.trim_start_matches('0');
            let trimmed_b = num_b_str.trim_start_matches('0');

            // Compare length first (longer number = larger value)
            let ord = trimmed_a
                .len()
                .cmp(&trimmed_b.len())
                .then_with(|| trimmed_a.cmp(trimmed_b))
                .then_with(|| num_a_str.len().cmp(&num_b_str.len()));

            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            // Compare non-digit characters case-insensitively
            let ca_lower = ca.to_ascii_lowercase();
            let cb_lower = cb.to_ascii_lowercase();

            match ca_lower.cmp(&cb_lower) {
                Ordering::Equal => {
                    a_chars.next();
                    b_chars.next();
                }
                other => return other,
            }
        }
    }

    // If one string ended earlier than the other
    match (a_chars.next(), b_chars.next()) {
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_natural_sort_numeric_sequences() {
        let mut list = vec![
            "page10.jpg",
            "page2.jpg",
            "page1.jpg",
            "page20.jpg",
            "page03.jpg",
        ];
        list.sort_by(|a, b| natural_cmp(a, b));

        assert_eq!(
            list,
            vec![
                "page1.jpg",
                "page2.jpg",
                "page03.jpg",
                "page10.jpg",
                "page20.jpg",
            ]
        );
    }

    #[test]
    fn test_natural_sort_mixed_case_and_prefixes() {
        let mut list = vec![
            "Cover.PNG",
            "00_Cover.png",
            "page_1.jpeg",
            "PAGE_2.jpeg",
            "page_10.jpeg",
        ];
        list.sort_by(|a, b| natural_cmp(a, b));

        assert_eq!(
            list,
            vec![
                "00_Cover.png",
                "Cover.PNG",
                "page_1.jpeg",
                "PAGE_2.jpeg",
                "page_10.jpeg",
            ]
        );
    }

    #[test]
    fn test_natural_sort_identical_numeric_values() {
        assert_eq!(natural_cmp("01.jpg", "1.jpg"), Ordering::Greater);
        assert_eq!(natural_cmp("page.jpg", "page.jpg"), Ordering::Equal);
    }

    #[test]
    fn test_natural_sort_empty_and_prefix() {
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
        assert_eq!(natural_cmp("", ""), Ordering::Equal);
        assert_eq!(natural_cmp("page", "page2"), Ordering::Less);
    }
}
