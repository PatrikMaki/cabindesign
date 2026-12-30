//! What to know about the rules for a small cabin in Finland, each with its source.
//! Read from the sources on 30 December 2026.

use crate::Lang;

pub struct Entry {
    title: (&'static str, &'static str),
    text: (&'static str, &'static str),
    pub source: &'static str,
    pub url: &'static str,
}

impl Entry {
    pub fn title(&self, lang: Lang) -> &'static str {
        lang.pick(self.title.0, self.title.1)
    }
    pub fn text(&self, lang: Lang) -> &'static str {
        lang.pick(self.text.0, self.text.1)
    }
}

const ACT: &str = "https://www.finlex.fi/fi/lainsaadanto/2023/751";
const SAFETY: &str = "https://www.finlex.fi/fi/lainsaadanto/2017/1007";
const FIRE: &str = "https://www.finlex.fi/fi/lainsaadanto/2017/848";
const ROOMS: &str = "https://www.finlex.fi/fi/lainsaadanto/2024/631";
const YARD: &str = "https://www.hel.fi/static/rakvv/ohjeet/Piharakennukset_ja_rakennelmat.pdf";
const LOFT: &str =
    "https://hel.fi/static/rakvv/ohjeet/Asunnon-parvi-ja-sen-kerrosalan-laskeminen.pdf";

pub const ENTRIES: &[Entry] = &[
    Entry {
        title: ("Milloin lupa tarvitaan", "When a permit is needed"),
        text: (
            "Lupa tarvitaan asuinrakennukselle aina ja muulle rakennukselle, kun se on vähintään 30 m² tai 120 m³. Katoksen raja on 50 m². Lupa voidaan vaatia pienemmältäkin, jos sillä on vähäistä suurempi vaikutus esimerkiksi maisemaan tai kulttuuriperintöön.",
            "A home always needs a permit; any other building does from 30 m² or 120 m³. For an open shelter the limit is 50 m². A smaller one may need it too, if it has more than a minor effect on, say, the landscape or cultural heritage.",
        ),
        source: "Rakentamislaki 751/2023, 42 §",
        url: ACT,
    },
    Entry {
        title: ("Kerrosala", "Floor area"),
        text: (
            "Kerrosala mitataan ulkoseinien ulkopinnasta. Yli 250 mm paksun seinän ylimenevä osa saa ylittää tontin rakennusoikeuden. Laki ei sano, että se nostaisi 30 m²:n lupakynnystä.",
            "Floor area is measured to the outer faces of the outer walls. What a wall has over 250 mm may go over the plot's building right. The act does not say that it lifts the 30 m² permit limit.",
        ),
        source: "Rakentamislaki 751/2023, 9 §",
        url: ACT,
    },
    Entry {
        title: ("Hella ja muu varustelu", "Cooking stove and fittings"),
        text: (
            "Helsingin ohje: rakennuksesta tulee asuinrakennus, jos siihen asennetaan hella, eikä lupavapaassa voi asua ympäri vuoden. Tulisija, WC, vesi, viemäri ja sähköt ovat sallittuja. Aitta mainitaan esimerkkinä lupavapaasta. Muut kunnat voivat tulkita toisin.",
            "Helsinki's guide: a building becomes a home if a cooking stove is put in, and nobody may live all year in one built without a permit. A fireplace, toilet, water, drain and electricity are allowed. A sleeping shed (aitta) is named as an example that needs no permit. Other municipalities may differ.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
    Entry {
        title: ("Rakennusoikeus ja kaava", "Building right and plan"),
        text: (
            "Myös lupavapaa rakennus tarvitsee rakennusoikeutta ja kaavan mukaisen paikan, ja sen on täytettävä tekniset määräykset. Vastuu on rakentajalla. Ranta-alueella ja kaavasta poikettaessa voidaan tarvita poikkeamislupa.",
            "A building without a permit still needs building right and a place the plan allows, and must meet the technical rules. The builder is responsible. By the shore, or against the plan, an exemption may be needed.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
    Entry {
        title: ("Etäisyys naapuriin", "Distance to neighbours"),
        text: (
            "Jos naapurirakennus on alle 8 metrin päässä, palon leviämistä on rajoitettava rakenteilla tai muuten.",
            "If a neighbour's building is less than 8 metres away, the spread of fire must be limited by the structure or otherwise.",
        ),
        source: "Asetus paloturvallisuudesta 848/2017",
        url: FIRE,
    },
    Entry {
        title: ("Etäisyys rajaan", "Distance to the boundary"),
        text: (
            "Helsingissä rakennus sijoitetaan vähintään 4 m tontin rajasta, ellei kaava määrää toisin, ja tulisija ja hormi vähintään 4 m naapurin rajasta. Oman kunnan rakennusjärjestys voi vaatia enemmän, varsinkin rannassa.",
            "In Helsinki a building stands at least 4 m from the plot's boundary unless the plan says otherwise, and a fireplace and flue at least 4 m from the neighbour's. Your municipality's building ordinance may ask for more, above all by the shore.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
    Entry {
        title: ("Parven koko ja kerrosala", "The loft's size and floor area"),
        text: (
            "Helsingin ohje: parvi on enintään 30 % alapuolisesta huoneistoalasta, avoin vähintään yhdeltä sivulta, ja yli 1,6 m korkea osa lasketaan kerrosalaan. Kiinteä parvi vaatii luvan. Kevyt rakennelma, joka ei liity tilan rakenteisiin, rinnastuu huonekaluun.",
            "Helsinki's guide: a loft is at most 30 % of the home's area below, open on at least one side, and the part with over 1.6 m of headroom counts as floor area. A fixed loft needs a permit. A light structure not tied to the building is like furniture.",
        ),
        source: "Helsinki: Asunnon parvi, 11/2025",
        url: LOFT,
    },
    Entry {
        title: ("Varatie parvelta", "Second way out of the loft"),
        text: (
            "Varatieikkunan vapaan aukon on oltava vähintään 600 mm korkea ja 500 mm leveä ja mittojen summan vähintään 1500 mm. Karmi pienentää aukkoa, joten itse ikkunan on oltava suurempi. Helsingin ohje vaatii pientalon parvelta aina varatien.",
            "The clear opening of an escape window must be at least 600 mm high and 500 mm wide, and the two together at least 1500 mm. The frame takes its share, so the window itself must be larger. Helsinki's guide always asks for a second way out of a loft in a small house.",
        ),
        source: "Asetus käyttöturvallisuudesta 1007/2017, 15 §",
        url: SAFETY,
    },
    Entry {
        title: ("Kaide", "Railing"),
        text: (
            "Kaide tarvitaan yli 0,5 m putoamiskorkeudella. Asunnon sisällä riittää 0,9 m, kun pudotus on alle 3 m, muuten 1 m. Jos lapset pääsevät paikalle ja pudotus on yli 0,7 m, kaiteessa ei saa olla kiipeilyn mahdollistavia vaakaosia, ja pystypinnojen väli on enintään 100 mm.",
            "A railing is needed where one can fall more than 0.5 m. Inside a home 0.9 m is enough if the fall is under 3 m, otherwise 1 m. Where children can go and the fall is over 0.7 m, it must have no level parts to climb on, and gaps between uprights are 100 mm at most.",
        ),
        source: "Asetus käyttöturvallisuudesta 1007/2017, 7–8 §",
        url: SAFETY,
    },
    Entry {
        title: ("Portaat", "Stairs"),
        text: (
            "Asunnon sisäportaan nousu on enintään 190 mm ja etenemä vähintään 250 mm. Muihin kuin asumisen välttämättömiin tiloihin riittää 220 / 220 mm. Leveys on yleensä vähintään 850 mm. Kysy, miten kunta soveltaa tätä matalaan nukkumaparveen ja lupavapaaseen mökkiin.",
            "Stairs inside a home rise at most 190 mm and go at least 250 mm a step. To rooms not necessary for living, 220 / 220 mm will do. The width is usually at least 850 mm. Ask how your municipality applies this to a low sleeping loft and a cabin without a permit.",
        ),
        source: "Asetus käyttöturvallisuudesta 1007/2017, 3–4 §",
        url: SAFETY,
    },
    Entry {
        title: ("Kulkukorkeus", "Height to walk under"),
        text: (
            "Huoneen kulkuväylän on oltava vähintään 2100 mm korkea.",
            "A way through a room must be at least 2100 mm high.",
        ),
        source: "Asetus käyttöturvallisuudesta 1007/2017, 14 §",
        url: SAFETY,
    },
    Entry {
        title: ("Huonekorkeus ja ikkunat", "Room height and windows"),
        text: (
            "Pientalon asuinhuone: vähintään 7 m², korkeus 2,4 m ja ikkunan valoaukko 1/10 huonealasta. Nämä eivät koske vapaa-ajan asuntoa, mutta ovat hyviä suunnitteluohjeita.",
            "A room to live in, in a small house: at least 7 m², 2.4 m high, with window glass of 1/10 of the area. These do not apply to holiday homes, but are good guidance.",
        ),
        source: "Asetus asuintiloista 631/2024, 1 ja 4–5 §",
        url: ROOMS,
    },
    Entry {
        title: ("Jätevedet", "Waste water"),
        text: (
            "Helsingin ohjeen mukaan talousvesien käsittelyjärjestelmä vaatii aina rakentamisluvan alueella, jolla ei ole vesi- ja viemäriverkostoa. Kysy kunnalta myös kuivakäymälästä ja harmaista vesistä.",
            "By Helsinki's guide a system for treating waste water always needs a permit where there is no water and sewer network. Ask your municipality about a dry toilet and grey water too.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
    Entry {
        title: ("Katos ja terassi", "Shelter and terrace"),
        text: (
            "Katos on avoin vähintään 30 % seinäalastaan. Helsingin esimerkeissä alle 50 m² katos saa olla kiinni alle 30 m² varastossa ilman lupaa. Kunnat tulkitsevat tätä eri tavoin. Mökkiin kiinteästi liittyvä terassi kannattaa näyttää kunnalle.",
            "A shelter is open for at least 30 % of its wall area. In Helsinki's examples one under 50 m² may join a store under 30 m² without a permit. Municipalities differ on this. Show them a terrace that is fixed to the cabin.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
    Entry {
        title: ("Ilmoitukset", "Whom to tell"),
        text: (
            "Helsingin ohje: yli 5 m² rakennus ilmoitetaan itse verottajalle, ja naapureille kerrotaan ennen rakentamista. Luvan tarpeen voi varmistaa neuvontapyynnöllä Lupapisteessä.",
            "Helsinki's guide: report a building over 5 m² to the tax office yourself, and tell the neighbours before building. You can confirm whether a permit is needed with a request for advice in Lupapiste.",
        ),
        source: "Helsinki: Piharakennukset ja rakennelmat, 3/2026",
        url: YARD,
    },
];
