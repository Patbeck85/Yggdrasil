//! PartyBooking Controller — Party Reservation & Management
//! Endpoints: GET /party/booking/{party_id}, POST /party/booking

use axum::extract::{Path, State};
use axum::response::Json;
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::server::WebServerState;

/// Party booking entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyBooking {
    pub booking_id: u32,
    pub party_id: u32,
    pub leader_id: u32,
    pub member_count: u16,
    pub max_members: u16,
    pub status: String, // "open", "closed", "full"
    pub created_at: i64,
}

/// Booking request
#[derive(Debug, Deserialize)]
pub struct PartyBookingRequest {
    pub party_id: u32,
    pub leader_id: u32,
    pub max_members: u16,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct PartyBookingErrorResponse {
    pub error: String,
    pub code: u16,
}

/// GET /party/booking/{party_id} — Retrieve party booking
pub async fn get_party_booking(
    State(_state): State<WebServerState>,
    Path(party_id): Path<u32>,
) -> Result<Json<PartyBooking>, (StatusCode, Json<PartyBookingErrorResponse>)> {
    debug!("Fetching party booking for party {}", party_id);

    let _ = party_id;

    Err((
        StatusCode::NOT_FOUND,
        Json(PartyBookingErrorResponse {
            error: format!("Party booking {party_id} not found"),
            code: StatusCode::NOT_FOUND.as_u16(),
        }),
    ))
}

/// POST /party/booking — Create a party booking
pub async fn create_party_booking(
    State(_state): State<WebServerState>,
    Json(_payload): Json<PartyBookingRequest>,
) -> Result<Json<PartyBooking>, (StatusCode, Json<PartyBookingErrorResponse>)> {
    info!("Creating party booking");

    Err((
        StatusCode::NOT_IMPLEMENTED,
        Json(PartyBookingErrorResponse {
            error: "Party booking creation not yet implemented".to_string(),
            code: StatusCode::NOT_IMPLEMENTED.as_u16(),
        }),
    ))
}

/// DELETE /party/booking/{booking_id} — Cancel a booking
pub async fn cancel_party_booking(
    State(_state): State<WebServerState>,
    Path(booking_id): Path<u32>,
) -> Result<Json<PartyBookingCancelResponse>, (StatusCode, Json<PartyBookingErrorResponse>)> {
    debug!("Cancelling party booking {}", booking_id);

    let _ = booking_id;

    Err((
        StatusCode::NOT_IMPLEMENTED,
        Json(PartyBookingErrorResponse {
            error: "Party booking cancellation not yet implemented".to_string(),
            code: StatusCode::NOT_IMPLEMENTED.as_u16(),
        }),
    ))
}

/// Cancel response
#[derive(Debug, Serialize)]
pub struct PartyBookingCancelResponse {
    pub success: bool,
    pub booking_id: u32,
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_party_booking_serialization() {
        let booking = PartyBooking {
            booking_id: 1,
            party_id: 100,
            leader_id: 42,
            member_count: 4,
            max_members: 12,
            status: "open".to_string(),
            created_at: 1234567890,
        };
        let json = serde_json::to_string(&booking).expect("operation failed");
        assert!(json.contains("100"));
        assert!(json.contains("open"));
        assert!(json.contains("1234567890"));
    }

    #[test]
    fn test_party_booking_request_deserialization() {
        let input = r#"{"party_id":100,"leader_id":42,"max_members":12}"#;
        let req: PartyBookingRequest = serde_json::from_str(input).expect("operation failed");
        assert_eq!(req.party_id, 100);
        assert_eq!(req.leader_id, 42);
        assert_eq!(req.max_members, 12);
    }

    #[test]
    fn test_party_booking_cancel_response_serialization() {
        let resp = PartyBookingCancelResponse {
            success: true,
            booking_id: 1,
        };
        let json = serde_json::to_string(&resp).expect("operation failed");
        assert!(json.contains("true"));
        assert!(json.contains("1"));
    }

    #[test]
    fn test_party_booking_error_response_serialization() {
        let err = PartyBookingErrorResponse {
            error: "Not found".to_string(),
            code: 404,
        };
        let json = serde_json::to_string(&err).expect("operation failed");
        assert!(json.contains("Not found"));
        assert!(json.contains("404"));
    }
}
