//! venomscope: TUI para montar e gerar payloads do msfvenom.
//!
//! Regra de dependência (herdada do msfscope): `catalog`, `venom` e `store` são
//! lógica pura, testada, sem rede nem processo. `ui` só lê `App`. Só `main` toca
//! processo (o msfvenom) e terminal.

#![forbid(unsafe_code)]

pub mod app;
pub mod catalog;
pub mod store;
pub mod ui;
pub mod util;
pub mod venom;
