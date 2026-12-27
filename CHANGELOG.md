# Changelog

## Unreleased

## 0.5.0

- Supports `laravel-rust` 0.7.0 with `laravel-aws` 0.5. laravel-sns-channel 0.4.x stays on `laravel-rust` 0.5 and `laravel-aws` 0.4. No API changes; nothing else was forced. The crate makes no database writes.

## 0.4.0

- Supports `laravel-rust` 0.5.0 with `laravel-aws` 0.4. laravel-sns-channel 0.3.x stays on `laravel-rust` 0.4 and `laravel-aws` 0.3. No API changes; nothing else was forced. The crate makes no database writes, so the retry after a lost connection doesn't touch it.

## 0.3.0

- Supports `laravel-rust` 0.4.0 with `laravel-aws` 0.3. laravel-sns-channel 0.2.x stays on `laravel-rust` 0.3 and `laravel-aws` 0.2. No API changes; nothing else was forced.
- Added the packages.atomesh.io page as the crate's homepage on crates.io.

## 0.2.1

- Reorganized the source into folders and rewrote the README; no API changes.

## 0.2.0

- Supports `laravel-rust` 0.3.0, which it now requires, with `laravel-aws` 0.2. For `laravel-rust` 0.2, stay on 0.1.
- No changes to the crate's API: 0.3.0's breaking changes (the database drivers, CSRF's `403`, fallbacks) don't touch it.

## 0.1.0

- First release: publishes notifications through Amazon SNS as text messages, to topics, FIFO ones included, and as APNs and FCM pushes to platform endpoints.
