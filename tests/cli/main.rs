//! Runs the real program against a local mock server.

#[cfg(unix)]
mod app_bundle;
mod collections;
mod curl;
mod editing;
mod history;
mod mock_server;
mod rules;
mod saved_requests;
mod sending;
mod transfers;
mod workspace;
