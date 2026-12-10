//! The face-name selector grammar agents write for edges and faces, shared by the exact and mesh
//! kernels: `"lid.top"` (edges around those faces), `"lid.top & lid.wall"` (edges where they meet),
//! `"lid"` (every face of the primitive `lid`), `"lid.seg*"` (a prefix), `"*"` (everything), and
//! several terms joined by commas.

/// A face's name: the primitive it came from and its full `source.role` text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceName<'a> {
    pub source: &'a str,
    pub text: &'a str,
}

/// One comma-separated term of a selector.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Term<'a> {
    /// Edges bounding faces that match.
    Around(&'a str),
    /// Edges with a matching face on each side.
    Between(&'a str, &'a str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector<'a> {
    terms: Vec<Term<'a>>,
}

impl<'a> Selector<'a> {
    pub fn parse(selector: &'a str) -> Self {
        let terms = selector
            .split(',')
            .map(str::trim)
            .filter(|term| !term.is_empty())
            .map(|term| match term.split_once('&') {
                Some((first, second)) => Term::Between(first.trim(), second.trim()),
                None => Term::Around(term),
            })
            .collect();
        Self { terms }
    }

    /// Whether the edge between faces `first` and `second` is selected.
    pub fn picks_edge(&self, first: FaceName, second: FaceName) -> bool {
        self.terms.iter().any(|term| match term {
            Term::Around(pattern) => matches(pattern, first) || matches(pattern, second),
            Term::Between(one, other) => {
                (matches(one, first) && matches(other, second)) || (matches(one, second) && matches(other, first))
            }
        })
    }

    /// Whether a face is selected; only plain terms name faces.
    pub fn picks_face(&self, face: FaceName) -> bool {
        self.terms.iter().any(|term| matches!(term, Term::Around(pattern) if matches(pattern, face)))
    }
}

/// `*` matches every face, `lid` every face of `lid`, `lid.top` that one name, `lid.seg*` a prefix.
fn matches(pattern: &str, face: FaceName) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return face.text.starts_with(prefix);
    }
    if pattern.contains('.') { face.text == pattern } else { face.source == pattern }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: FaceName = FaceName { source: "lid", text: "lid.top" };
    const WALL: FaceName = FaceName { source: "lid", text: "lid.wall" };
    const BASE: FaceName = FaceName { source: "base", text: "base.top" };

    #[test]
    fn patterns_match_names_sources_and_prefixes() {
        for pattern in ["*", "lid", "lid.top", "lid.t*"] {
            assert!(Selector::parse(pattern).picks_face(TOP), "{pattern}");
        }
        for pattern in ["lid.wall", "li", "base"] {
            assert!(!Selector::parse(pattern).picks_face(TOP), "{pattern}");
        }
    }

    #[test]
    fn edges_are_picked_around_faces_or_between_two() {
        assert!(Selector::parse("lid.top").picks_edge(WALL, TOP));
        assert!(Selector::parse("lid.wall & lid.top").picks_edge(TOP, WALL));
        assert!(!Selector::parse("lid.top & base.top").picks_edge(TOP, WALL));
        assert!(Selector::parse("lid.top & base.top, lid.wall").picks_edge(BASE, WALL));
        assert!(!Selector::parse("lid.top & lid.wall").picks_face(TOP), "pairs name edges, not faces");
    }
}
