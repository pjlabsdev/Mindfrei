//! Links der Punkte: ins Netz oder zur Folie eines anderen Punkts derselben Seite.

use super::*;
use crate::links::LinkTarget;

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Erste Folie je Punkt; seine eigene geht vor einer, auf der er nur Stichpunkt ist.
pub(super) fn targets(slides: &[Slide]) -> HashMap<(usize, NodeId), usize> {
    let mut out = HashMap::new();
    for (i, s) in slides.iter().enumerate() {
        if let Some(id) = s.head {
            out.entry((s.page, id)).or_insert(i + 1);
        }
    }
    for (i, s) in slides.iter().enumerate() {
        for id in s.topics() {
            out.entry((s.page, id)).or_insert(i + 1);
        }
    }
    out
}

/// Links einer Folie: was am Text jedes Punkts steht, und die Beziehungen dazu.
#[derive(Default)]
pub(super) struct Rels {
    pub runs: HashMap<NodeId, String>,
    pub xml: String,
}

impl Rels {
    /// Eine Adresse, die PowerPoint nicht annähme, und ein Ziel ohne Folie bekommen keinen Link:
    /// Eine Beziehung ins Leere macht die ganze Datei unlesbar.
    pub fn new(slide: &Slide, targets: &HashMap<(usize, NodeId), usize>) -> Self {
        let mut out = Rels::default();
        for id in slide.topics() {
            let Some(l) = slide.map.nodes[id].link.as_deref().filter(|_| !out.runs.contains_key(&id)) else { continue };
            let k = out.runs.len() + 1;
            let (rel, action) = match crate::links::resolve(l, None) {
                Some(LinkTarget::Topic(uid)) => {
                    let Some(n) = crate::slides::node_of(slide.map, &uid).and_then(|t| targets.get(&(slide.page, t))) else { continue };
                    (format!("Type=\"{REL}/slide\" Target=\"slide{n}.xml\""), " action=\"ppaction://hlinksldjump\"")
                }
                Some(LinkTarget::Url(u)) => {
                    let Some(u) = web_link(&u) else { continue };
                    (format!("Type=\"{REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"", xa(&u)), "")
                }
                _ => continue,
            };
            out.xml.push_str(&format!("<Relationship Id=\"link{k}\" {rel}/>"));
            out.runs.insert(id, format!("<a:hlinkClick r:id=\"link{k}\"{action}/>"));
        }
        out
    }
}
