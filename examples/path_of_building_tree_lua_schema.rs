#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapKey {
    String(String),
    Integer(u64),
}

impl<'de> serde::Deserialize<'de> for MapKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        if let Ok(num) = s.parse::<u64>() {
            Ok(MapKey::Integer(num))
        } else {
            Ok(MapKey::String(s))
        }
    }
}

impl serde::Serialize for MapKey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            MapKey::String(s) => s.serialize(serializer),
            MapKey::Integer(n) => n.to_string().serialize(serializer),
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct FlavourTextRect {
    pub height: i64,
    pub width: i64,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct AscendanciesItem {
    pub id: String,
    pub name: String,
    #[serde(rename = "flavourText")]
    pub flavour_text: Option<String>,
    #[serde(rename = "flavourTextColour")]
    pub flavour_text_colour: Option<String>,
    #[serde(rename = "flavourTextRect")]
    pub flavour_text_rect: Option<FlavourTextRect>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ClassesItem {
    pub ascendancies: Vec<AscendanciesItem>,
    pub base_dex: i64,
    pub base_int: i64,
    pub base_str: i64,
    pub name: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct CharacterAttributes {
    #[serde(rename = "Dexterity")]
    pub dexterity: i64,
    #[serde(rename = "Intelligence")]
    pub intelligence: i64,
    #[serde(rename = "Strength")]
    pub strength: i64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Classes {
    #[serde(rename = "DexClass")]
    pub dex_class: i64,
    #[serde(rename = "DexIntClass")]
    pub dex_int_class: i64,
    #[serde(rename = "IntClass")]
    pub int_class: i64,
    #[serde(rename = "StrClass")]
    pub str_class: i64,
    #[serde(rename = "StrDexClass")]
    pub str_dex_class: i64,
    #[serde(rename = "StrDexIntClass")]
    pub str_dex_int_class: i64,
    #[serde(rename = "StrIntClass")]
    pub str_int_class: i64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Constants {
    #[serde(rename = "PSSCentreInnerRadius")]
    pub psscentre_inner_radius: i64,
    #[serde(rename = "characterAttributes")]
    pub character_attributes: CharacterAttributes,
    pub classes: Classes,
    #[serde(rename = "orbitRadii")]
    pub orbit_radii: Vec<i64>,
    #[serde(rename = "skillsPerOrbit")]
    pub skills_per_orbit: Vec<i64>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Background {
    pub image: String,
    #[serde(rename = "isHalfImage")]
    pub is_half_image: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct GroupsItem {
    pub background: Background,
    pub nodes: Vec<String>,
    pub orbits: Vec<i64>,
    pub x: serde_json::Value,
    pub y: f64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct NodesValue {
    pub group: i64,
    pub icon: String,
    #[serde(rename = "in")]
    pub in_: serde_json::Value,
    #[serde(rename = "isNotable")]
    pub is_notable: Option<bool>,
    pub name: String,
    pub orbit: i64,
    #[serde(rename = "orbitIndex")]
    pub orbit_index: i64,
    pub out: Vec<String>,
    pub recipe: Option<Vec<String>>,
    #[serde(rename = "reminderText")]
    pub reminder_text: Option<Vec<String>>,
    pub skill: i64,
    pub stats: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Points {
    #[serde(rename = "ascendancyPoints")]
    pub ascendancy_points: i64,
    #[serde(rename = "totalPoints")]
    pub total_points: i64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Root {
    pub classes: Vec<ClassesItem>,
    pub constants: Constants,
    pub groups: Vec<GroupsItem>,
    #[serde(rename = "jewelSlots")]
    pub jewel_slots: Vec<i64>,
    pub max_x: i64,
    pub max_y: i64,
    pub min_x: i64,
    pub min_y: i64,
    pub nodes: std::collections::HashMap<MapKey, NodesValue>,
    pub points: Points,
    pub tree: String,
}

