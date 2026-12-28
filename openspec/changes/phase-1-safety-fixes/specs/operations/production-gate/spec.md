# Spec Delta

## Purpose
Settings the server refuses to start with when `environment = "production"`, so an unsafe configuration cannot reach a live shop by accident.

## ADDED Requirements

### Requirement: Production refuses an open staff surface
In production the system SHALL refuse to start when any staff allowlist entry covers more than a /8 (IPv4) or /32 (IPv6) network, including combinations that together cover everything (e.g. `0.0.0.0/1` and `128.0.0.0/1`), and SHALL name the offending entry in its error. The full wildcards `0.0.0.0/0` and `::/0` are the only exceptions: the owner may set them on purpose, and the server SHALL warn at startup when one is listed without the other.

#### Scenario: Split wildcard
- **WHEN** production starts with `staff_allowed_ips = ["0.0.0.0/1", "128.0.0.0/1"]`
- **THEN** the server refuses to start and names both entries

#### Scenario: Shop address
- **WHEN** production starts with `staff_allowed_ips = ["203.0.113.0/24"]`
- **THEN** the gate passes

### Requirement: Production refuses Square until approved
In production the system SHALL refuse to start when Square is configured (any of the Square access token, location or device settings present) unless `square_payments_approved` is on. It SHALL always refuse the Square API base override in production. Development and test environments are unaffected.

#### Scenario: Square configured without approval
- **WHEN** production starts with the Square token, location and device set and `square_payments_approved` off
- **THEN** the server refuses to start and says Square payments are not approved for production

#### Scenario: API base override in production
- **WHEN** production starts with the Square API base override set
- **THEN** the server refuses to start, whatever the approval setting

#### Scenario: Development
- **WHEN** a dev environment starts with the Square stub settings
- **THEN** the server starts as before
