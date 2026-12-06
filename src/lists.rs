//! Port of humanize's `src/humanize/lists.py`.

use std::fmt::Display;

/// `natural_list`: the items joined with commas and a final `and`, each written with its
/// `Display`. The word `and` is never translated, as in humanize.
///
/// ```
/// use python_humanize_rs::natural_list;
/// assert_eq!(natural_list(["one", "two", "three"]), "one, two and three");
/// assert_eq!(natural_list([1, 2]), "1 and 2");
/// assert_eq!(natural_list(["one"]), "one");
/// assert_eq!(natural_list(Vec::<String>::new()), "");
/// ```
pub fn natural_list<I>(items: I) -> String
where
    I: IntoIterator,
    I::Item: Display,
{
    let items: Vec<String> = items.into_iter().map(|item| item.to_string()).collect();
    match items.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
