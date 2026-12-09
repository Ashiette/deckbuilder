//! Scryfall's card JSON, and its conversion into the app's own rows.
//!
//! Only the fields the app uses are declared; every optional Scryfall field is an `Option`
//! so that an unusual card (token, art card, reversible card...) never fails to parse.
//! The full JSON is also kept in `printing.raw`, so new fields can be read later
//! without fetching everything again.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct ScryCard {
    pub id: String,
    pub oracle_id: Option<String>,
    pub name: String,
    pub lang: String,
    pub layout: String,
    pub mana_cost: Option<String>,
    pub cmc: Option<f64>,
    pub type_line: Option<String>,
    pub oracle_text: Option<String>,
    pub colors: Option<Vec<String>>,
    #[serde(default)]
    pub color_identity: Vec<String>,
    pub produced_mana: Option<Vec<String>>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub legalities: HashMap<String, String>,
    pub game_changer: Option<bool>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
    pub set: String,
    pub set_name: String,
    pub collector_number: String,
    pub rarity: String,
    pub artist: Option<String>,
    pub printed_name: Option<String>,
    pub image_uris: Option<ImageUris>,
    pub card_faces: Option<Vec<ScryFace>>,
    pub all_parts: Option<Vec<RelatedCard>>,
    #[serde(default)]
    pub prices: Prices,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScryFace {
    pub name: String,
    pub oracle_id: Option<String>,
    pub mana_cost: Option<String>,
    pub type_line: Option<String>,
    pub oracle_text: Option<String>,
    pub colors: Option<Vec<String>>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
    pub artist: Option<String>,
    pub printed_name: Option<String>,
    pub image_uris: Option<ImageUris>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ImageUris {
    pub small: Option<String>,
    pub normal: Option<String>,
    pub large: Option<String>,
    pub png: Option<String>,
    pub art_crop: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RelatedCard {
    pub id: String,
    pub component: String,
    pub name: String,
    pub type_line: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Prices {
    pub eur: Option<String>,
    pub eur_foil: Option<String>,
}

/// One face of a card, as stored in `card.faces` (JSON).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Face {
    pub name: String,
    pub mana_cost: Option<String>,
    pub type_line: Option<String>,
    pub oracle_text: Option<String>,
    pub colors: Option<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
}

/// A token a card can create, as stored in `card.tokens` (JSON).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TokenRef {
    pub scryfall_id: String,
    pub name: String,
    pub type_line: Option<String>,
}

/// Row of the `card` table: one per card, whatever the printing.
#[derive(Debug, Clone, PartialEq)]
pub struct CardRow {
    pub oracle_id: String,
    pub name: String,
    pub layout: String,
    pub mana_cost: Option<String>,
    pub cmc: f64,
    pub type_line: String,
    pub oracle_text: Option<String>,
    /// Colours in WUBRG order, e.g. "WB"; "" for colourless.
    pub colors: String,
    pub color_identity: String,
    pub produced_mana: String,
    pub keywords: Vec<String>,
    pub game_changer: bool,
    pub commander_legality: Option<String>,
    pub faces: Vec<Face>,
    pub tokens: Vec<TokenRef>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
}

/// Image links of one face of a printing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceImages {
    pub small: Option<String>,
    pub normal: Option<String>,
    pub large: Option<String>,
    pub png: Option<String>,
    pub art_crop: Option<String>,
}

/// Row of the `printing` table: one per printing.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintingRow {
    pub scryfall_id: String,
    pub oracle_id: String,
    pub set_code: String,
    pub set_name: String,
    pub collector_number: String,
    pub rarity: String,
    pub lang: String,
    pub artist: Option<String>,
    pub printed_name: Option<String>,
    pub front: FaceImages,
    /// Only for double-faced cards whose faces have their own pictures.
    pub back: Option<FaceImages>,
    pub price_eur: Option<f64>,
    pub price_eur_foil: Option<f64>,
}

const WUBRG: [&str; 5] = ["W", "U", "B", "R", "G"];

/// Joins colour letters in the usual W, U, B, R, G order (C for colourless mana is kept last).
pub fn ordered_colors(list: &[String]) -> String {
    let mut out: String = WUBRG
        .iter()
        .filter(|c| list.iter().any(|x| x == *c))
        .copied()
        .collect();
    if list.iter().any(|x| x == "C") {
        out.push('C');
    }
    out
}

impl From<&ImageUris> for FaceImages {
    fn from(u: &ImageUris) -> Self {
        FaceImages {
            small: u.small.clone(),
            normal: u.normal.clone(),
            large: u.large.clone(),
            png: u.png.clone(),
            art_crop: u.art_crop.clone(),
        }
    }
}

impl ScryCard {
    /// Some layouts (reversible cards) have no top-level oracle ID: the front face carries it.
    pub fn oracle_id(&self) -> Option<String> {
        self.oracle_id.clone().or_else(|| {
            self.card_faces
                .as_ref()
                .and_then(|f| f.first())
                .and_then(|f| f.oracle_id.clone())
        })
    }

    fn front_face(&self) -> Option<&ScryFace> {
        self.card_faces.as_ref().and_then(|f| f.first())
    }

    pub fn to_rows(&self) -> Option<(CardRow, PrintingRow)> {
        let oracle_id = self.oracle_id()?;
        let front = self.front_face();

        // Colours: the card's own, or its front face's for double-faced cards.
        let colors = self
            .colors
            .as_ref()
            .or_else(|| front.and_then(|f| f.colors.as_ref()))
            .map(|c| ordered_colors(c))
            .unwrap_or_default();

        let mana_cost = self.mana_cost.clone().filter(|m| !m.is_empty()).or_else(|| {
            self.card_faces.as_ref().map(|faces| {
                faces
                    .iter()
                    .map(|f| f.mana_cost.clone().unwrap_or_default())
                    .collect::<Vec<_>>()
                    .join(" // ")
            })
        });

        let faces: Vec<Face> = self
            .card_faces
            .iter()
            .flatten()
            .map(|f| Face {
                name: f.name.clone(),
                mana_cost: f.mana_cost.clone(),
                type_line: f.type_line.clone(),
                oracle_text: f.oracle_text.clone(),
                colors: f.colors.as_ref().map(|c| ordered_colors(c)),
                power: f.power.clone(),
                toughness: f.toughness.clone(),
                loyalty: f.loyalty.clone(),
            })
            .collect();

        let tokens = self
            .all_parts
            .iter()
            .flatten()
            .filter(|p| p.component == "token" && p.id != self.id)
            .map(|p| TokenRef {
                scryfall_id: p.id.clone(),
                name: p.name.clone(),
                type_line: p.type_line.clone(),
            })
            .collect();

        let card = CardRow {
            oracle_id: oracle_id.clone(),
            name: self.name.clone(),
            layout: self.layout.clone(),
            mana_cost,
            cmc: self.cmc.unwrap_or(0.0),
            type_line: self
                .type_line
                .clone()
                .or_else(|| front.and_then(|f| f.type_line.clone()))
                .unwrap_or_default(),
            oracle_text: self.oracle_text.clone(),
            colors,
            color_identity: ordered_colors(&self.color_identity),
            produced_mana: self.produced_mana.as_deref().map(ordered_colors).unwrap_or_default(),
            keywords: self.keywords.clone(),
            game_changer: self.game_changer.unwrap_or(false),
            commander_legality: self.legalities.get("commander").cloned(),
            faces,
            tokens,
            power: self.power.clone().or_else(|| front.and_then(|f| f.power.clone())),
            toughness: self.toughness.clone().or_else(|| front.and_then(|f| f.toughness.clone())),
            loyalty: self.loyalty.clone().or_else(|| front.and_then(|f| f.loyalty.clone())),
        };

        // Pictures: on the card itself, or on each face for double-faced cards.
        let (front_imgs, back_imgs) = match &self.image_uris {
            Some(u) => (FaceImages::from(u), None),
            None => {
                let faces = self.card_faces.as_deref().unwrap_or(&[]);
                (
                    faces.first().and_then(|f| f.image_uris.as_ref()).map(FaceImages::from).unwrap_or_default(),
                    faces.get(1).and_then(|f| f.image_uris.as_ref()).map(FaceImages::from),
                )
            }
        };

        let printing = PrintingRow {
            scryfall_id: self.id.clone(),
            oracle_id,
            set_code: self.set.to_uppercase(),
            set_name: self.set_name.clone(),
            collector_number: self.collector_number.clone(),
            rarity: self.rarity.clone(),
            lang: self.lang.clone(),
            artist: self.artist.clone().or_else(|| front.and_then(|f| f.artist.clone())),
            printed_name: self
                .printed_name
                .clone()
                .or_else(|| front.and_then(|f| f.printed_name.clone())),
            front: front_imgs,
            back: back_imgs,
            price_eur: self.prices.eur.as_deref().and_then(|p| p.parse().ok()),
            price_eur_foil: self.prices.eur_foil.as_deref().and_then(|p| p.parse().ok()),
        };

        Some((card, printing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> ScryCard {
        serde_json::from_str(json).expect("fixture parses")
    }

    #[test]
    fn colours_come_out_in_wubrg_order() {
        let v: Vec<String> = ["G", "B", "W", "C"].iter().map(|s| s.to_string()).collect();
        assert_eq!(ordered_colors(&v), "WBGC");
    }

    #[test]
    fn normal_card() {
        let c = parse(include_str!("../../tests/fixtures/normal.json"));
        let (card, p) = c.to_rows().unwrap();
        assert_eq!(card.name, "Sheoldred, Whispering One");
        assert_eq!(card.colors, "B");
        assert_eq!(card.color_identity, "B");
        assert_eq!(card.cmc, 7.0);
        assert_eq!(card.commander_legality.as_deref(), Some("legal"));
        assert!(card.faces.is_empty());
        assert_eq!(p.set_code, "NPH");
        assert_eq!(p.price_eur, Some(12.5));
        assert_eq!(p.price_eur_foil, None);
        assert!(p.front.small.is_some());
        assert!(p.back.is_none());
    }

    #[test]
    fn double_faced_card_uses_front_face() {
        let c = parse(include_str!("../../tests/fixtures/transform.json"));
        let (card, p) = c.to_rows().unwrap();
        assert_eq!(card.colors, "R", "front face colours");
        assert_eq!(card.mana_cost.as_deref(), Some("{2}{R} // "));
        assert_eq!(card.faces.len(), 2);
        assert_eq!(card.power.as_deref(), Some("3"));
        assert!(p.front.small.as_deref().unwrap().contains("front"));
        assert!(p.back.as_ref().unwrap().small.as_deref().unwrap().contains("back"));
    }

    #[test]
    fn reversible_card_takes_oracle_id_from_face() {
        let c = parse(include_str!("../../tests/fixtures/reversible.json"));
        let (card, _) = c.to_rows().unwrap();
        assert_eq!(card.oracle_id, "11111111-2222-3333-4444-555555555555");
    }

    #[test]
    fn tokens_are_listed() {
        let c = parse(include_str!("../../tests/fixtures/token_maker.json"));
        let (card, _) = c.to_rows().unwrap();
        assert_eq!(card.tokens.len(), 1);
        assert_eq!(card.tokens[0].name, "Goblin");
    }
}
