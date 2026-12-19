/// Simple arithmetic expression evaluator for calc action
pub fn evaluate_expr(expr: &str) -> Result<f64, String> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err("Empty expression".to_string());
    }

    parse_expr(expr)
}

fn parse_expr(input: &str) -> Result<f64, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Empty expression".to_string());
    }

    let mut chars = input.chars().peekable();
    let result = parse_addition(&mut chars)?;

    let remaining_str: String = chars.collect::<String>().trim().to_string();
    if !remaining_str.is_empty() {
        return Err(format!("Unexpected characters: {}", remaining_str));
    }

    Ok(result)
}

fn parse_addition(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<f64, String> {
    let mut result = parse_multiplication(chars)?;

    loop {
        skip_whitespace(chars);
        match chars.peek() {
            Some(&'+') => {
                chars.next();
                let right = parse_multiplication(chars)?;
                result += right;
            }
            Some(&'-') => {
                chars.next();
                let right = parse_multiplication(chars)?;
                result -= right;
            }
            _ => break,
        }
    }

    Ok(result)
}

fn parse_multiplication(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<f64, String> {
    let mut result = parse_unary(chars)?;

    loop {
        skip_whitespace(chars);
        match chars.peek() {
            Some(&'*') => {
                chars.next();
                let right = parse_unary(chars)?;
                result *= right;
            }
            Some(&'/') => {
                chars.next();
                let right = parse_unary(chars)?;
                if right == 0.0 {
                    return Err("Division by zero".to_string());
                }
                result /= right;
            }
            _ => break,
        }
    }

    Ok(result)
}

fn parse_unary(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<f64, String> {
    skip_whitespace(chars);

    match chars.peek() {
        Some(&'-') => {
            chars.next();
            Ok(-parse_unary(chars)?)
        }
        Some(&'+') => {
            chars.next();
            parse_unary(chars)
        }
        _ => parse_primary(chars),
    }
}

fn parse_primary(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<f64, String> {
    skip_whitespace(chars);

    match chars.peek() {
        Some(&'(') => {
            chars.next();
            let result = parse_addition(chars)?;
            skip_whitespace(chars);
            if chars.next() != Some(')') {
                return Err("Missing closing parenthesis".to_string());
            }
            Ok(result)
        }
        Some(c) if c.is_ascii_digit() => parse_number(chars),
        _ => Err("Expected number or '('".to_string()),
    }
}

fn parse_number(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<f64, String> {
    let mut num_str = String::new();

    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            num_str.push(c);
            chars.next();
        } else {
            break;
        }
    }

    if num_str.is_empty() {
        return Err("Expected number".to_string());
    }

    num_str.parse::<f64>().map_err(|_| "Invalid number".to_string())
}

fn skip_whitespace(chars: &mut std::iter::Peekable<std::str::Chars>) {
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_addition() {
        assert_eq!(evaluate_expr("2+2").unwrap(), 4.0);
    }

    #[test]
    fn test_simple_subtraction() {
        assert_eq!(evaluate_expr("5-3").unwrap(), 2.0);
    }

    #[test]
    fn test_multiplication() {
        assert_eq!(evaluate_expr("3*4").unwrap(), 12.0);
    }

    #[test]
    fn test_division() {
        assert_eq!(evaluate_expr("8/2").unwrap(), 4.0);
    }

    #[test]
    fn test_parentheses() {
        assert_eq!(evaluate_expr("(2+3)*4").unwrap(), 20.0);
    }

    #[test]
    fn test_operator_precedence() {
        assert_eq!(evaluate_expr("2+3*4").unwrap(), 14.0);
    }

    #[test]
    fn test_whitespace() {
        assert_eq!(evaluate_expr("2 + 2").unwrap(), 4.0);
    }

    #[test]
    fn test_negative() {
        assert_eq!(evaluate_expr("-5+3").unwrap(), -2.0);
    }

    #[test]
    fn test_division_by_zero() {
        assert!(evaluate_expr("1/0").is_err());
    }
}
