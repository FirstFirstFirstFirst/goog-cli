pub(crate) fn split_addresses(header: &str) -> Vec<String> {
    let mut addresses = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut angle_depth = 0usize;
    let mut previous = '\0';
    for ch in header.chars() {
        match ch {
            '"' if previous != '\\' => in_quotes = !in_quotes,
            '<' if !in_quotes => angle_depth += 1,
            '>' if !in_quotes => angle_depth = angle_depth.saturating_sub(1),
            ',' if !in_quotes && angle_depth == 0 => {
                push_address(&mut addresses, &current);
                current.clear();
                previous = ch;
                continue;
            }
            _ => {}
        }
        current.push(ch);
        previous = ch;
    }
    push_address(&mut addresses, &current);
    addresses
}

fn push_address(addresses: &mut Vec<String>, address: &str) {
    let address = address.trim();
    if !address.is_empty() {
        addresses.push(address.to_string());
    }
}

pub(crate) fn address_email(address: &str) -> String {
    let email = match (address.rfind('<'), address.rfind('>')) {
        (Some(start), Some(end)) if start < end => &address[start + 1..end],
        _ => address,
    };
    email.trim().to_ascii_lowercase()
}

pub(crate) fn same_address(left: &str, right: &str) -> bool {
    address_email(left) == address_email(right)
}
