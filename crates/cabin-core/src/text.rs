//! Finnish and English names. Every text is a pair, so none can lack a translation.

use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Fi,
    En,
}

impl Lang {
    pub fn pick<'a>(self, fi: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Fi => fi,
            Lang::En => en,
        }
    }

    /// A number with the language's decimal separator.
    pub fn number(self, value: f64, decimals: usize) -> String {
        let text = format!("{value:.decimals$}");
        match self {
            Lang::Fi => text.replace('.', ","),
            Lang::En => text,
        }
    }
}

impl FurnitureKind {
    pub fn name(self, lang: Lang) -> &'static str {
        let (fi, en) = match self {
            Self::Futon => ("Patja / futon", "Mattress / futon"),
            Self::Bed => ("Sänky", "Bed"),
            Self::Sofa => ("Sohva", "Sofa"),
            Self::Table => ("Pöytä", "Table"),
            Self::LowTable => ("Matala pöytä", "Low table"),
            Self::Chair => ("Tuoli", "Chair"),
            Self::Cabinet => ("Kaappi", "Cabinet"),
            Self::Shelf => ("Hylly", "Shelf"),
            Self::TatamiPlatform => ("Tatamikoroke", "Tatami platform"),
            Self::StairChest => ("Porraskaappi", "Stair chest"),
            Self::Ladder => ("Tikkaat", "Ladder"),
            Self::KitchenCounter => ("Keittotaso", "Counter"),
            Self::CookingStove => ("Hella", "Cooking stove"),
            Self::WoodStove => ("Kamina", "Wood stove"),
            Self::SaunaStove => ("Kiuas", "Sauna stove"),
            Self::Toilet => ("WC-istuin", "Toilet"),
            Self::Shower => ("Suihku", "Shower"),
        };
        lang.pick(fi, en)
    }
}

impl OpeningKind {
    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::Door => lang.pick("Ovi", "Door"),
            Self::SlidingDoor => lang.pick("Liukuovi", "Sliding door"),
            Self::Window => lang.pick("Ikkuna", "Window"),
        }
    }
}

impl Element {
    pub fn name(&self, lang: Lang) -> &'static str {
        match self {
            Self::Partition(_) => lang.pick("Väliseinä", "Partition"),
            Self::Opening(o) => o.kind.name(lang),
            Self::Loft(_) => lang.pick("Parvi", "Loft"),
            Self::Furniture(f) => f.kind.name(lang),
        }
    }
}
