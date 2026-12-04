//! `{calculator expression="1500*0.18"}`: a sum, worked out. It takes
//! numbers, `+ - * / ^` (and `×`, `÷`), brackets, and `%` after a number for
//! a percentage (`18%` is 0.18).

/// Works out a sum.
pub fn evaluate(expression: &str) -> Result<f64, String> {
    let chars: Vec<char> = expression.chars().filter(|c| !c.is_whitespace()).collect();
    let mut parser = Parser { chars, at: 0, source: expression };
    if parser.chars.is_empty() {
        return Err("{calculator} needs a sum, like expression=\"1500*0.18\".".into());
    }
    let value = parser.sum()?;
    if parser.at < parser.chars.len() {
        return Err(parser.bad());
    }
    if !value.is_finite() {
        return Err(format!("“{expression}” has no answer."));
    }
    Ok(value)
}

/// A number as a person writes it: 270, not 270.00000000000003.
pub fn number_text(value: f64) -> String {
    let text = format!("{value:.10}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

struct Parser<'a> {
    chars: Vec<char>,
    at: usize,
    source: &'a str,
}

impl Parser<'_> {
    fn bad(&self) -> String {
        format!("“{}” is not a sum Lummo can work out.", self.source)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Terms added and taken away.
    fn sum(&mut self) -> Result<f64, String> {
        let mut value = self.product()?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.at += 1;
            let rhs = self.product()?;
            value = if op == '+' { value + rhs } else { value - rhs };
        }
        Ok(value)
    }

    /// Factors multiplied and divided.
    fn product(&mut self) -> Result<f64, String> {
        let mut value = self.signed()?;
        while let Some(op @ ('*' | '/' | '×' | '÷')) = self.peek() {
            self.at += 1;
            let rhs = self.signed()?;
            if matches!(op, '*' | '×') {
                value *= rhs;
            } else if rhs == 0.0 {
                return Err(format!("“{}” divides by zero.", self.source));
            } else {
                value /= rhs;
            }
        }
        Ok(value)
    }

    /// A minus or plus before a power: -2^2 is -4.
    fn signed(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('-') => {
                self.at += 1;
                Ok(-self.signed()?)
            }
            Some('+') => {
                self.at += 1;
                self.signed()
            }
            _ => self.power(),
        }
    }

    /// `^`, from the right: 2^3^2 is 2^9.
    fn power(&mut self) -> Result<f64, String> {
        let base = self.percent()?;
        if self.peek() == Some('^') {
            self.at += 1;
            let exponent = self.signed()?;
            return Ok(base.powf(exponent));
        }
        Ok(base)
    }

    fn percent(&mut self) -> Result<f64, String> {
        let mut value = self.atom()?;
        while self.peek() == Some('%') {
            self.at += 1;
            value /= 100.0;
        }
        Ok(value)
    }

    fn atom(&mut self) -> Result<f64, String> {
        if self.peek() == Some('(') {
            self.at += 1;
            let value = self.sum()?;
            if self.peek() != Some(')') {
                return Err(self.bad());
            }
            self.at += 1;
            return Ok(value);
        }
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.at += 1;
        }
        let number: String = self.chars[start..self.at].iter().collect();
        number.parse().map_err(|_| self.bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(expression: &str) -> String {
        number_text(evaluate(expression).unwrap())
    }

    #[test]
    fn works_out_sums() {
        let cases = [
            ("1500*0.18", "270"),
            ("1500 * 18%", "270"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("10 / 4", "2.5"),
            ("10 ÷ 4 × 2", "5"),
            ("-2^2", "-4"),
            ("2^-1", "0.5"),
            ("2^3^2", "512"),
            ("--3", "3"),
            ("1/3", "0.3333333333"),
            (".5 + .25", "0.75"),
            ("0.1 + 0.2", "0.3"),
            ("-0", "0"),
        ];
        for (expression, expected) in cases {
            assert_eq!(answer(expression), expected, "{expression}");
        }
    }

    #[test]
    fn says_what_it_cannot_work_out() {
        for expression in ["", "  ", "2 +", "(1 + 2", "1 + 2)", "two", "1..2", "5 % 2", "1 / 0", "10^1000"] {
            assert!(evaluate(expression).is_err(), "{expression}");
        }
        assert!(evaluate("1/0").unwrap_err().contains("divides by zero"));
    }
}
