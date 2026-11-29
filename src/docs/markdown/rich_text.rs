#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) strikethrough: bool,
    pub(super) code: bool,
    pub(super) link: Option<String>,
}

impl Marks {
    pub(super) fn code() -> Self {
        Self {
            code: true,
            ..Self::default()
        }
    }

    fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StyledRun {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) marks: Marks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum InlineObjectKind {
    Image(String),
    Footnote(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InlineObject {
    pub(super) offset: usize,
    pub(super) kind: InlineObjectKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct RichText {
    pub(super) text: String,
    pub(super) runs: Vec<StyledRun>,
    pub(super) objects: Vec<InlineObject>,
    length: usize,
}

impl RichText {
    pub(super) fn plain(text: &str) -> Self {
        let mut rich = Self::default();
        rich.push(text, &Marks::default());
        rich
    }

    pub(super) fn push(&mut self, text: &str, marks: &Marks) {
        if text.is_empty() {
            return;
        }
        let start = self.length;
        self.text.push_str(text);
        self.length += text.encode_utf16().count();
        if marks.is_plain() {
            return;
        }
        if let Some(previous) = self.runs.last_mut() {
            if previous.end == start && previous.marks == *marks {
                previous.end = self.length;
                return;
            }
        }
        self.runs.push(StyledRun {
            start,
            end: self.length,
            marks: marks.clone(),
        });
    }

    pub(super) fn push_object(&mut self, kind: InlineObjectKind) {
        self.objects.push(InlineObject {
            offset: self.length,
            kind,
        });
    }

    pub(super) fn append(&mut self, other: &RichText) {
        let offset = self.length;
        self.text.push_str(&other.text);
        self.length += other.length;
        self.runs.extend(other.runs.iter().map(|run| StyledRun {
            start: run.start + offset,
            end: run.end + offset,
            marks: run.marks.clone(),
        }));
        self.objects
            .extend(other.objects.iter().map(|object| InlineObject {
                offset: object.offset + offset,
                kind: object.kind.clone(),
            }));
    }

    pub(super) fn joined(paragraphs: &[RichText], separator: &str) -> Self {
        let mut joined = Self::default();
        for (position, paragraph) in paragraphs.iter().enumerate() {
            if position > 0 {
                joined.push(separator, &Marks::default());
            }
            joined.append(paragraph);
        }
        joined
    }

    pub(super) fn len(&self) -> usize {
        self.length
    }

    pub(super) fn is_blank(&self) -> bool {
        self.text.trim().is_empty() && self.objects.is_empty()
    }
}
