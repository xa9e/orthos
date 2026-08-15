# Changelog

## [2.4.0] - 2026-08-13

### Added

- добавлена поддержка HTTP/2 для public API
- новый API-шлюз понимает OpenAPI 3.1
- добавлен `request_id` в JSON-логи

### Changed

- PostgreSQL driver обновлён до v0.8.4
- retry policy теперь использует exponential backoff with jitter
- p99 latency пишется в Prometheus histogram

### Fixed

- исправлен race condition в worker pool
- хеш и хэш SHA-256 теперь одинаково распознаются в документации
- `don't repeat yourself` не считается русской орфографической ошибкой

## [2.3.1] - 2026-08-01

- security fix для OAuth 2.0 callback
- обновлён C++ SDK
