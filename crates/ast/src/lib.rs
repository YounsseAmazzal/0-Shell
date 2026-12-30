#[derive(Default)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub redirects: Vec<(Redirect, String)>,
}

pub enum Redirect {
    Input,
    Output,
    Append,
}
