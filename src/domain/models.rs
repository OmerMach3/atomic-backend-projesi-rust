use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionRequest {
    pub player_name: String,
    pub reaction_ms: i64,
    pub distance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaceMessage {
    #[serde(rename = "type")]
    pub msg_type: String,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players_or_results: Option<Vec<String>>,
    #[serde(default)]
    pub player_name: Option<String>,
    #[serde(default)]
    pub reaction_time: Option<i64>,
    #[serde(default)]
    pub distance_meters: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionPayload {
    pub player_name: Option<String>,
    pub reaction_time: Option<i64>,
    pub distance_meters: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum IncomingCommand {
    Join {
        #[serde(rename = "playerName")]
        player_name: String,
    },
    StartRace,
    Reaction {
        #[serde(flatten)]
        message: ReactionPayload,
    },
    Brake,
}
