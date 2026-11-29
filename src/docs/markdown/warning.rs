use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkdownWarning {
    TitleStyle,
    SubtitleStyle,
    Underline,
    Superscript,
    Subscript,
    InternalLink,
    PendingSuggestion,
    Break,
    Equation,
    TableOfContents,
    UnsupportedObject,
    MergedTableCell,
    TableCellBlock,
    ImageUrlLifetime,
}

impl MarkdownWarning {
    pub fn message(self) -> &'static str {
        match self {
            Self::TitleStyle => "Title-styled paragraphs were exported as level 1 headings",
            Self::SubtitleStyle => "Subtitle-styled paragraphs were exported as plain paragraphs",
            Self::Underline => "underline has no Markdown form and was dropped",
            Self::Superscript => "superscript has no Markdown form and was dropped",
            Self::Subscript => "subscript has no Markdown form and was dropped",
            Self::InternalLink => {
                "links to headings, bookmarks or tabs were exported as plain text"
            }
            Self::PendingSuggestion => {
                "pending suggested insertions and deletions were both exported as ordinary text"
            }
            Self::Break => "page and column breaks have no Markdown form and were dropped",
            Self::Equation => "equations have no Markdown form and were dropped",
            Self::TableOfContents => "tables of contents were dropped",
            Self::UnsupportedObject => {
                "embedded objects without an image (such as drawings) were dropped"
            }
            Self::MergedTableCell => {
                "merged table cells have no Markdown form and were exported unmerged"
            }
            Self::TableCellBlock => {
                "lists, headings and nested tables inside table cells were flattened to text"
            }
            Self::ImageUrlLifetime => {
                "image links point to Google-hosted URLs that expire about 30 minutes after export"
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownWarnings(BTreeMap<MarkdownWarning, usize>);

impl MarkdownWarnings {
    pub(super) fn add(&mut self, warning: MarkdownWarning) {
        *self.0.entry(warning).or_default() += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn count(&self, warning: MarkdownWarning) -> usize {
        self.0.get(&warning).copied().unwrap_or_default()
    }

    pub fn iter(&self) -> impl Iterator<Item = (MarkdownWarning, usize)> + '_ {
        self.0.iter().map(|(warning, count)| (*warning, *count))
    }
}
