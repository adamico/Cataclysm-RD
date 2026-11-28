/// A greeting addressed to someone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Greeting {
    text: String,
}

impl Greeting {
    /// The full greeting text.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Greets `name`, or the world when `name` is blank.
pub fn greet(name: &str) -> Greeting {
    let name = name.trim();
    let who = if name.is_empty() { "world" } else { name };
    Greeting {
        text: format!("Hello, {who}!"),
    }
}
