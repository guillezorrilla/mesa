//! Several questions an agent asks at once, asked of the person one after another as Mesa answers
//! one at a time: each has an id of its own, and the answers go back together.

/// The id of the answer to question `at` of the several request `id` asks together.
pub(crate) fn part(id: &str, at: usize) -> String {
    format!("{id}:{at}")
}

/// Whether `id` is a `part`: an answer kept in the journal, which the agent does not hear yet.
pub(crate) fn is_part(id: &str) -> bool {
    id.rsplit_once(':')
        .is_some_and(|(_, at)| !at.is_empty() && at.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Clone)]
pub(crate) struct OneByOne {
    ids: Vec<String>,
    answers: Vec<Option<String>>,
}

impl OneByOne {
    pub fn new(ids: Vec<String>) -> OneByOne {
        OneByOne {
            answers: vec![None; ids.len()],
            ids,
        }
    }

    /// The questions' ids, in the order they are asked.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Which question `id` is.
    pub fn asks(&self, id: &str) -> Option<usize> {
        self.ids.iter().position(|own| own == id)
    }

    /// The questions not answered yet.
    pub fn open(&self) -> impl Iterator<Item = usize> {
        let all = self.answers.iter().enumerate();
        all.filter(|(_, answer)| answer.is_none()).map(|(at, _)| at)
    }

    /// Takes the answer to question `at`: all of them, once it was the last.
    pub fn answer(&mut self, at: usize, given: String) -> Option<Vec<String>> {
        self.answers[at] = Some(given);
        self.answers.iter().cloned().collect()
    }
}
