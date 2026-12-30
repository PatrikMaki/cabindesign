//! What the Finnish building rules and plain sense say about a design.
//!
//! Sources, read on 30 December 2026:
//! - Building Act (rakentamislaki 751/2023), section 42: a permit is needed for a residential
//!   building and for a building of at least 30 m² or 120 m³. Section 9: floor area is measured
//!   to the outer faces of the outer walls.
//!   <https://www.finlex.fi/fi/lainsaadanto/2023/751>
//! - Helsinki building control's loft guide, November 2025: a loft counts as floor area where the
//!   headroom is over 1.6 m, and is at most 30 % of the home's area. Other municipalities may
//!   read it otherwise.
//!   <https://hel.fi/static/rakvv/ohjeet/Asunnon-parvi-ja-sen-kerrosalan-laskeminen.pdf>
//!
//! - Decree on safety in use 1007/2017: stairs, railings, escape windows and walking height.
//!   <https://www.finlex.fi/fi/lainsaadanto/2017/1007>
//! - Helsinki building control's guide on yard buildings, March 2026.
//!   <https://www.hel.fi/static/rakvv/ohjeet/Piharakennukset_ja_rakennelmat.pdf>
//!
//! `guide` tells more of them, in words.
//!
//! The program never says a design is legal: that is for the municipality.

use crate::{
    geometry::{open_sides, stair_steps},
    measure::{Measures, loft_headroom, measure},
    model::*,
    text::Lang,
};

pub const AREA_LIMIT: f64 = 30.0;
pub const VOLUME_LIMIT: f64 = 120.0;
pub const LOFT_SHARE: f64 = 0.30;
/// Decree 1007/2017, section 14.
pub const WALKING_HEIGHT: Mm = 2100;

/// Whether a window is large enough to get out by (decree 1007/2017, section 15). The clear
/// opening counts, which the frame makes smaller than this.
fn escape_size(o: &Opening) -> bool {
    o.height >= 600 && o.width >= 500 && o.height + o.width >= 1500
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Good to know.
    Note,
    /// To be asked from the municipality.
    Ask,
    /// The parts do not fit together, or something is missing.
    Design,
    /// A building permit is needed.
    Permit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    AreaOverLimit,
    VolumeOverLimit,
    CookingStove,
    SleepingPlace,
    LoftCounted,
    LoftTooLarge,
    LoftStructure,
    LoftNoWayUp,
    LoftNoWindow,
    LoftWindowSmall,
    LoftNoRailing,
    SteepStairs,
    WasteWater,
    LittleDaylight,
    LoftOutside,
    LoftNoHeadroom,
    LowUnderLoft,
    PlotRules,
    Fireplace,
    NoDoor,
    OpeningDoesNotFit,
    OpeningsOverlap,
    PartitionOutside,
    FurnitureOutside,
    FurnitureTooHigh,
    FurnitureOverlap,
    FurnitureInWall,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub code: Code,
    pub severity: Severity,
    /// The parts it is about.
    pub items: Vec<Id>,
    fi: String,
    en: String,
}

impl Finding {
    pub fn message(&self, lang: Lang) -> &str {
        lang.pick(&self.fi, &self.en)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub measures: Measures,
    /// The most severe first.
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn needs_permit(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Permit)
    }
    pub fn has(&self, code: Code) -> bool {
        self.findings.iter().any(|f| f.code == code)
    }
}

struct Findings(Vec<Finding>);

impl Findings {
    fn add(
        &mut self,
        severity: Severity,
        code: Code,
        items: &[Id],
        fi: impl Into<String>,
        en: impl Into<String>,
    ) {
        self.0.push(Finding {
            code,
            severity,
            items: items.to_vec(),
            fi: fi.into(),
            en: en.into(),
        });
    }
}

pub fn check(c: &Cabin) -> Report {
    let measures = measure(c);
    let mut out = Findings(Vec::new());
    permit(c, &measures, &mut out);
    lofts(c, &measures, &mut out);
    walls(c, &mut out);
    daylight(c, &measures, &mut out);
    furniture(c, &mut out);
    out.0.sort_by_key(|f| std::cmp::Reverse(f.severity));
    Report {
        measures,
        findings: out.0,
    }
}

fn permit(c: &Cabin, m: &Measures, out: &mut Findings) {
    // A hair of tolerance, so that an area of exactly 30 m² is over the limit.
    if m.floor_area >= AREA_LIMIT - 1e-9 {
        out.add(
            Severity::Permit,
            Code::AreaOverLimit,
            &[],
            format!(
                "Kerrosala {} m² ei ole alle 30 m²: rakentamislupa tarvitaan (rakentamislaki 42 §).",
                Lang::Fi.number(m.floor_area, 2)
            ),
            format!(
                "The floor area {:.2} m² is not under 30 m²: a building permit is needed (Building Act, section 42).",
                m.floor_area
            ),
        );
    }
    if m.volume >= VOLUME_LIMIT - 1e-9 {
        out.add(
            Severity::Permit,
            Code::VolumeOverLimit,
            &[],
            format!(
                "Tilavuus {} m³ ei ole alle 120 m³: rakentamislupa tarvitaan (rakentamislaki 42 §).",
                Lang::Fi.number(m.volume, 1)
            ),
            format!(
                "The volume {:.1} m³ is not under 120 m³: a building permit is needed (Building Act, section 42).",
                m.volume
            ),
        );
    }
    let of = |test: fn(FurnitureKind) -> bool| -> Vec<Id> {
        c.furniture()
            .filter(|(_, f)| test(f.kind))
            .map(|(id, _)| id)
            .collect()
    };
    let stoves = of(|k| k == FurnitureKind::CookingStove);
    if !stoves.is_empty() {
        out.add(
            Severity::Permit,
            Code::CookingStove,
            &stoves,
            "Hella: rakennus tulkitaan yleensä asunnoksi tai vapaa-ajan asunnoksi, joka tarvitsee luvan koosta riippumatta.",
            "Cooking stove: the building is usually taken as a home or holiday home, which needs a permit whatever its size.",
        );
    }
    let sleeping = of(FurnitureKind::is_sleeping_place);
    if !sleeping.is_empty() {
        out.add(
            Severity::Ask,
            Code::SleepingPlace,
            &sleeping,
            "Nukkumapaikka: Helsingin ohjeessa aitta on lupavapaa, mutta ympäri vuoden ei saa asua. Muu kunta voi tulkita mökin vapaa-ajan asunnoksi ilman hellaakin. Kysy rakennusvalvonnasta.",
            "Sleeping place: in Helsinki's guide a sleeping shed needs no permit, but nobody may live there all year. Another municipality may take the cabin as a holiday home even without a cooking stove. Ask building control.",
        );
    }
    out.add(
        Severity::Ask,
        Code::PlotRules,
        &[],
        "Vaikka lupaa ei tarvittaisi, tontin rakennusoikeus, kaava, ranta-alue ja etäisyydet sitovat: esimerkiksi alle 8 m naapurirakennukseen vaatii palosuojausta. Tarkista kunnasta.",
        "Even without a permit, the plot's building right, the plan, shore rules and distances apply: for one, less than 8 m to a neighbour's building calls for fire protection. Check with the municipality.",
    );
    let water = of(|k| {
        use FurnitureKind as F;
        matches!(k, F::Toilet | F::Shower | F::KitchenCounter)
    });
    if !water.is_empty() {
        out.add(
            Severity::Ask,
            Code::WasteWater,
            &water,
            "WC, suihku tai tiskiallas: jätevesijärjestelmä voi tarvita oman luvan, jos viemäriverkkoa ei ole. Kysy myös kuivakäymälästä.",
            "Toilet, shower or sink: a waste water system may need a permit of its own where there is no sewer. Ask about a dry toilet too.",
        );
    }
    let fires = of(FurnitureKind::has_flue);
    if !fires.is_empty() {
        out.add(
            Severity::Note,
            Code::Fireplace,
            &fires,
            "Tulisija: noudata laitteen suojaetäisyyksiä ja kysy hormin vaatimukset. Helsingissä hormin on oltava vähintään 4 m naapurin rajasta. Ohjelma ei tarkista näitä.",
            "Fireplace: keep the device's safety distances and ask what the flue needs. In Helsinki it must be at least 4 m from the neighbour's boundary. The program does not check these.",
        );
    }
}

fn lofts(c: &Cabin, m: &Measures, out: &mut Findings) {
    let b = &c.building;
    let ids: Vec<Id> = c.lofts().map(|(id, _)| id).collect();
    if ids.is_empty() {
        return;
    }
    if m.loft_counted > 0.005 {
        out.add(
            Severity::Note,
            Code::LoftCounted,
            &ids,
            format!(
                "Parvesta {} m² on yli 1,6 m korkeaa ja laskettu kerrosalaan.",
                Lang::Fi.number(m.loft_counted, 2)
            ),
            format!(
                "{:.2} m² of the loft has over 1.6 m of headroom and is counted as floor area.",
                m.loft_counted
            ),
        );
    }
    if m.loft_area > m.room_area * LOFT_SHARE {
        out.add(
            Severity::Ask,
            Code::LoftTooLarge,
            &ids,
            format!(
                "Parvi on {} % huonealasta. Helsingin ohjeessa parvi on enintään 30 %; suurempi voidaan tulkita kerrokseksi.",
                Lang::Fi.number(100.0 * m.loft_area / m.room_area, 0)
            ),
            format!(
                "The loft is {:.0} % of the room area. Helsinki's guide allows 30 % at most; a larger one may be taken as a storey.",
                100.0 * m.loft_area / m.room_area
            ),
        );
    }
    out.add(
        Severity::Ask,
        Code::LoftStructure,
        &ids,
        "Parvi: Helsingin ohjeen mukaan kiinteän parven rakentaminen vaatii luvan, mutta kevyt, rakenteista irrallinen parvi rinnastuu huonekaluun. Kysy oman kuntasi tulkinta.",
        "Loft: by Helsinki's guide building a fixed loft needs a permit, but a light one not tied to the structure is like furniture. Ask how your municipality reads it.",
    );
    for (id, f) in c.furniture() {
        if f.kind == FurnitureKind::StairChest {
            let steps = stair_steps(f.height);
            let (rise, going) = (f.height / steps, f.width / steps);
            if rise > 220 || going < 220 {
                out.add(
                    Severity::Ask,
                    Code::SteepStairs,
                    &[id],
                    format!("Porraskaappi on jyrkkä: nousu {rise} mm, etenemä {going} mm. Asunnossa raja on väljimmilläänkin 220 / 220 mm. Kysy, sovelletaanko sitä matalaan nukkumaparveen."),
                    format!("The stair chest is steep: it rises {rise} mm and goes {going} mm a step. In a home the limit is 220 / 220 mm at its loosest. Ask whether it applies to a low sleeping loft."),
                );
            }
        }
    }
    for (id, l) in c.lofts() {
        let r = l.rect();
        if !b.inner().contains(&r) {
            out.add(
                Severity::Design,
                Code::LoftOutside,
                &[id],
                "Parvi menee ulkoseinän sisään tai ulos.",
                "The loft goes into or through an outer wall.",
            );
        }
        let headroom = loft_headroom(b, l);
        if headroom < 900.0 {
            out.add(
                Severity::Design,
                Code::LoftNoHeadroom,
                &[id],
                format!("Parvella on tilaa enintään {headroom:.0} mm: liian matala nukkumiseen."),
                format!("The loft has at most {headroom:.0} mm of headroom: too low to sleep in."),
            );
        }
        let under = l.level - l.thickness;
        if under < WALKING_HEIGHT {
            out.add(
                Severity::Design,
                Code::LowUnderLoft,
                &[id],
                format!("Parven alle jää {under} mm. Kulkuväylän korkeus on vähintään 2100 mm."),
                format!("{under} mm is left under the loft. A way through must be at least 2100 mm high."),
            );
        }
        // A way up touches the loft (or nearly) and reaches its level, give or take one step.
        let near = Rect {
            x0: r.x0 - 100,
            y0: r.y0 - 100,
            x1: r.x1 + 100,
            y1: r.y1 + 100,
        };
        let climb = c.furniture().any(|(_, f)| {
            f.kind.is_climb()
                && f.rect().intersection(&near).is_some()
                && f.z < l.level
                && f.z + f.height >= l.level - 300
        });
        if !climb {
            out.add(
                Severity::Design,
                Code::LoftNoWayUp,
                &[id],
                "Parvelle ei pääse: lisää tikkaat tai porraskaappi parven reunalle.",
                "There is no way up to the loft: add a ladder or a stair chest at its edge.",
            );
        }
        let windows: Vec<(Id, &Opening)> = c
            .openings()
            .filter(|(_, o)| {
                o.kind == OpeningKind::Window
                    && !matches!(o.wall, WallRef::Partition(_))
                    && o.sill + o.height > l.level + 300
                    && c.wall(o.wall).is_some_and(|w| {
                        w.slice(o.offset, o.offset + o.width)
                            .intersection(&near)
                            .is_some()
                    })
            })
            .collect();
        if !windows.is_empty() && !windows.iter().any(|(_, o)| escape_size(o)) {
            out.add(
                Severity::Design,
                Code::LoftWindowSmall,
                &[windows[0].0],
                "Parven ikkuna on liian pieni varatieksi: vapaa aukko vähintään 600 mm korkea ja 500 mm leveä, summa vähintään 1500 mm.",
                "The loft's window is too small to escape by: the clear opening must be at least 600 mm high and 500 mm wide, together at least 1500 mm.",
            );
        }
        let needed = if l.level < 3000 { 900 } else { 1000 };
        if l.railing < needed && !open_sides(c, l).is_empty() {
            out.add(
                Severity::Design,
                Code::LoftNoRailing,
                &[id],
                format!("Parven avoimelle reunalle tarvitaan vähintään {needed} mm korkea kaide."),
                format!("The loft's open side needs a railing at least {needed} mm high."),
            );
        }
        if windows.is_empty() {
            out.add(
                Severity::Design,
                Code::LoftNoWindow,
                &[id],
                "Parvella ei ole ikkunaa. Nukkumaparvelta pitää päästä ulos myös varatietä, esimerkiksi avattavasta ikkunasta.",
                "The loft has no window. A sleeping loft needs a second way out, such as a window that opens.",
            );
        }
    }
}

/// Whether an opening is within its wall and under the roof.
fn opening_fits(c: &Cabin, o: &Opening) -> bool {
    let Some(wall) = c.wall(o.wall) else {
        return false;
    };
    let corner = match o.wall {
        WallRef::Partition(_) => 0,
        _ => c.building.wall_thickness,
    };
    if o.offset < corner || o.offset + o.width > wall.length() - corner {
        return false;
    }
    let r = wall.slice(o.offset, o.offset + o.width);
    let roof = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)]
        .into_iter()
        .map(|(x, y)| c.building.roof_height(f64::from(x), f64::from(y)))
        .fold(f64::MAX, f64::min);
    let top = wall.height.map_or(roof, |h| f64::from(h).min(roof));
    f64::from(o.sill + o.height) <= top + 0.5
}

fn walls(c: &Cabin, out: &mut Findings) {
    let door = c
        .openings()
        .any(|(_, o)| o.kind != OpeningKind::Window && !matches!(o.wall, WallRef::Partition(_)));
    if !door {
        out.add(
            Severity::Design,
            Code::NoDoor,
            &[],
            "Mökissä ei ole ulko-ovea.",
            "The cabin has no outer door.",
        );
    }
    for (id, p) in c.partitions() {
        if !c.building.inner().contains(&p.rect()) {
            out.add(
                Severity::Design,
                Code::PartitionOutside,
                &[id],
                "Väliseinä menee ulkoseinän sisään tai ulos.",
                "A partition goes into or through an outer wall.",
            );
        }
    }
    let openings: Vec<_> = c.openings().collect();
    for (n, (id, o)) in openings.iter().enumerate() {
        if !opening_fits(c, o) {
            out.add(
                Severity::Design,
                Code::OpeningDoesNotFit,
                &[*id],
                format!("{} ei mahdu seinäänsä.", o.kind.name(Lang::Fi)),
                format!("{} does not fit in its wall.", o.kind.name(Lang::En)),
            );
        }
        for (other_id, other) in &openings[n + 1..] {
            let overlap = |a: Mm, a_len: Mm, b: Mm, b_len: Mm| a < b + b_len && b < a + a_len;
            if o.wall == other.wall
                && overlap(o.offset, o.width, other.offset, other.width)
                && overlap(o.sill, o.height, other.sill, other.height)
            {
                out.add(
                    Severity::Design,
                    Code::OpeningsOverlap,
                    &[*id, *other_id],
                    "Kaksi ovea tai ikkunaa on päällekkäin.",
                    "Two doors or windows overlap.",
                );
            }
        }
    }
}

fn daylight(c: &Cabin, m: &Measures, out: &mut Findings) {
    let glass: f64 = c
        .openings()
        .filter(|(_, o)| o.kind == OpeningKind::Window && !matches!(o.wall, WallRef::Partition(_)))
        .map(|(_, o)| f64::from(o.width) * f64::from(o.height) / 1e6)
        .sum();
    if glass < m.room_area / 10.0 {
        out.add(
            Severity::Note,
            Code::LittleDaylight,
            &[],
            "Ikkunoita on alle 1/10 huonealasta. Raja koskee asuntoja, ei vapaa-ajan asuntoja, mutta mökistä voi tulla hämärä.",
            "The windows are under 1/10 of the room area. The limit is for homes, not holiday homes, but the cabin may be dim.",
        );
    }
}

fn furniture(c: &Cabin, out: &mut Findings) {
    let all: Vec<_> = c.furniture().collect();
    for (n, (id, f)) in all.iter().enumerate() {
        let r = f.rect();
        let (fi, en) = (f.kind.name(Lang::Fi), f.kind.name(Lang::En));
        if !c.building.inner().contains(&r) {
            out.add(
                Severity::Design,
                Code::FurnitureOutside,
                &[*id],
                format!("{fi} menee ulkoseinän sisään tai ulos."),
                format!("{en}: goes into or through an outer wall."),
            );
            continue;
        }
        let top = f.z + f.height;
        let roof = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)]
            .into_iter()
            .map(|(x, y)| c.building.roof_height(f64::from(x), f64::from(y)))
            .fold(f64::MAX, f64::min);
        let hits_loft = !f.kind.is_climb()
            && c.lofts().any(|(_, l)| {
                f.z < l.level && top > l.level - l.thickness && l.rect().intersection(&r).is_some()
            });
        if f64::from(top) > roof || hits_loft {
            out.add(
                Severity::Design,
                Code::FurnitureTooHigh,
                &[*id],
                format!("{fi} osuu kattoon tai parveen."),
                format!("{en}: hits the roof or a loft."),
            );
        }
        for (wall_id, p) in c.partitions() {
            if p.rect().intersection(&r).is_some() && p.height.is_none_or(|h| f.z < h) {
                out.add(
                    Severity::Design,
                    Code::FurnitureInWall,
                    &[*id, wall_id],
                    format!("{fi} on väliseinän sisällä."),
                    format!("{en}: is inside a partition."),
                );
            }
        }
        for (other_id, other) in &all[n + 1..] {
            let same_height = f.z < other.z + other.height && other.z < top;
            if same_height && r.intersection(&other.rect()).is_some() {
                out.add(
                    Severity::Design,
                    Code::FurnitureOverlap,
                    &[*id, *other_id],
                    format!("{fi} ja {} ovat päällekkäin.", other.kind.name(Lang::Fi)),
                    format!("{en} and {} overlap.", other.kind.name(Lang::En)),
                );
            }
        }
    }
}
