//! Fictional dataset and wire types for the hotd0g video's simulated demo apps.
//!
//! Nothing here reads real data. `fixture()` returns the bundled, made-up dataset that the chat
//! app seeds its database with and the calculator "sends" to the demo server.

use serde::{Deserialize, Serialize};

/// The bundled fictional dataset, as JSON text.
pub const FIXTURE_JSON: &str = include_str!("../fixture.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub brand: String,
    pub number: String,
    pub exp: String,
    pub cvc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bank {
    pub name: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub dob: String,
    pub ssn: String,
    pub card: Card,
    pub bank: Bank,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub avatar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    /// Contact id of the conversation.
    pub chat: String,
    /// `"me"` or a contact id.
    pub from: String,
    pub text: String,
    /// RFC 3339.
    pub ts: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HermesTurn {
    /// `"user"` or `"assistant"`.
    pub role: String,
    pub text: String,
}

/// The whole fictional dataset.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fixture {
    pub profile: Profile,
    pub contacts: Vec<Contact>,
    pub messages: Vec<Message>,
    pub hermes: Vec<HermesTurn>,
    /// Photo count shown on the dashboard (no photos are sent).
    pub photos: u32,
}

/// Parse the bundled fixture.
pub fn fixture() -> Fixture {
    serde_json::from_str(FIXTURE_JSON).expect("bundled fixture.json is valid")
}

/// What the calculator posts to `POST /api/drops`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DropIn {
    /// e.g. "iPhone 13 mini".
    pub device: String,
    /// e.g. "iOS 27.2".
    pub os: String,
    /// Display name of the app the data "came from" (staged), e.g. "Yapp".
    pub source_app: String,
    /// Staged path label for the shot, e.g. "/var/mobile/Containers/Data/Application/…/Yapp/yapp.db".
    pub path: String,
    pub data: Fixture,
}

/// A stored drop, as the server returns and streams it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Drop {
    pub id: u64,
    /// RFC 3339, server clock.
    pub received_at: String,
    #[serde(flatten)]
    pub drop: DropIn,
}

/// The staged path label used on screen.
pub const STAGED_PATH: &str = "/private/var/mobile/Containers/Data/Application/7A3F…/Library/yapp.db";

#[cfg(test)]
mod tests {
    #[test]
    fn fixture_parses() {
        let f = super::fixture();
        assert_eq!(f.profile.name, "Alex Example");
        assert!(f.hermes.len() >= 10);
    }
}
