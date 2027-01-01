//! Favoriten: bis zu drei Designs, die vorne im Menüband (Layout › Design) stehen. Die Plätze sind
//! fest; was frei ist, füllt die Oberfläche wie bisher mit den ersten der gezeigten Gruppen.

use super::*;

/// So viele Designs zeigt das Menüband nebeneinander.
pub const PLACES: usize = 3;
/// Vorsatz für ein eigenes Design; Vorlagen stehen mit ihrem Namen da.
const OWN_MARK: &str = "own:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub name: String,
    /// eines der eigenen Designs
    pub own: bool,
}

impl Favorite {
    fn key(&self) -> String {
        if self.own { format!("{OWN_MARK}{}", self.name) } else { self.name.clone() }
    }

    fn from_key(key: &str) -> Option<Favorite> {
        let (name, own) = key.strip_prefix(OWN_MARK).map_or((key, false), |n| (n, true));
        (!name.is_empty()).then(|| Favorite { name: name.into(), own })
    }
}

impl Choice {
    /// Wer auf dem Platz `i` (ab 0) steht.
    pub fn favorite(&self, i: usize) -> Option<Favorite> {
        self.favorites.get(i).and_then(|k| Favorite::from_key(k))
    }

    /// Platz (ab 0) eines Designs.
    pub fn place_of(&self, f: &Favorite) -> Option<usize> {
        let key = f.key();
        self.favorites.iter().take(PLACES).position(|k| *k == key)
    }

    pub fn free_place(&self) -> Option<usize> {
        (0..PLACES).find(|&i| self.favorite(i).is_none())
    }

    /// Stellt ein Design auf einen Platz. Stand es schon auf einem anderen, tauschen die beiden.
    pub fn put_favorite(&mut self, f: &Favorite, place: usize) {
        let place = place.min(PLACES - 1);
        self.favorites.resize(PLACES, String::new());
        if let Some(old) = self.place_of(f) {
            self.favorites.swap(old, place);
        } else {
            self.favorites[place] = f.key();
        }
        self.trim();
    }

    pub fn drop_favorite(&mut self, f: &Favorite) {
        let key = f.key();
        self.favorites.iter_mut().filter(|k| **k == key).for_each(String::clear);
        self.trim();
    }

    fn trim(&mut self) {
        self.favorites.truncate(PLACES);
        while self.favorites.last().is_some_and(String::is_empty) {
            self.favorites.pop();
        }
    }
}

fn listing(c: &Choice) -> Json {
    (0..PLACES).map(|i| c.favorite(i).map_or_else(|| json!({"position": i + 1, "name": null}), |f| json!({"position": i + 1, "name": f.name, "own": f.own}))).collect()
}

/// Die Vorlage oder das eigene Design dieses Namens; ohne `own` geht die Vorlage vor.
fn known(name: &str, own: Option<bool>) -> Result<Favorite> {
    let built = || crate::theme::designs().into_iter().find(|d| same(d.name, name)).map(|d| Favorite { name: d.name.into(), own: false });
    let saved = || crate::designs::list().iter().find(|d| same(&d.name, name)).map(|d| Favorite { name: d.name.clone(), own: true });
    match own {
        Some(true) => saved(),
        Some(false) => built(),
        None => built().or_else(saved),
    }
    .ok_or_else(|| format!("Design „{}“ nicht gefunden", name.trim()))
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.designFavorites", "Design-Favoriten", [], None, "{} – die drei Plätze vorne im Menüband: [{position, name|null, own: bool}]", always, |_, _| Ok(listing(&load()))),
        cmd!(query "style.designFavorite", "Design-Favorit festlegen", [], None, "{name: Designvorlage oder eigenes Design, position?: 1–3 (sonst der erste freie Platz), on?: false (kein Favorit mehr), own?: bool (bei gleichem Namen)} oder {clear: true} – gilt für alle Maps und ändert keine; Ergebnis wie inspect.designFavorites", always, |_, p| {
            let mut c = load();
            if p.get("clear").and_then(Json::as_bool) == Some(true) {
                c.favorites.clear();
            } else {
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                let own = p.get("own").and_then(Json::as_bool);
                if p.get("on").and_then(Json::as_bool) == Some(false) {
                    // auch ein inzwischen gelöschtes Design lässt sich austragen
                    let all = (0..PLACES).filter_map(|i| c.favorite(i)).filter(|f| same(&f.name, name) && own.is_none_or(|o| o == f.own));
                    let gone: Vec<Favorite> = all.collect();
                    if gone.is_empty() {
                        return Err(format!("„{}“ ist kein Favorit", name.trim()));
                    }
                    gone.iter().for_each(|f| c.drop_favorite(f));
                } else {
                    let f = known(name, own)?;
                    let place = match p.get("position") {
                        Some(v) => v.as_u64().filter(|n| (1..=PLACES as u64).contains(n)).ok_or("`position` ist 1, 2 oder 3")? as usize - 1,
                        None => c.place_of(&f).or_else(|| c.free_place()).ok_or("Alle drei Plätze sind belegt: `position` angeben")?,
                    };
                    c.put_favorite(&f, place);
                }
            }
            store(&c)?;
            Ok(listing(&c))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(name: &str) -> Favorite {
        Favorite { name: name.into(), own: false }
    }

    #[test]
    fn places_stay_where_they_are() {
        let mut c = Choice::default();
        c.put_favorite(&built("Sternbild"), 2);
        assert_eq!((c.favorite(0), c.free_place(), c.place_of(&built("Sternbild"))), (None, Some(0), Some(2)));
        c.put_favorite(&built("Buntglas"), 0);
        // an einen belegten Platz: die beiden tauschen
        c.put_favorite(&built("Buntglas"), 2);
        assert_eq!((c.favorite(0), c.favorite(2)), (Some(built("Sternbild")), Some(built("Buntglas"))));
        c.put_favorite(&Favorite { name: "Sternbild".into(), own: true }, 1);
        assert_eq!(c.favorites, ["Sternbild", "own:Sternbild", "Buntglas"]);
        c.drop_favorite(&built("Buntglas"));
        c.drop_favorite(&built("Sternbild"));
        assert_eq!(c.favorites, ["", "own:Sternbild"]);
    }
}
