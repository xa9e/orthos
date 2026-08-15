---
title: API latency spike
owner: platform-sre
status: active
---

# Runbook: рост latency у API

## Симптомы

- p95 latency > 500 ms в течение 10 минут
- `5xx_rate` > 2%
- растёт consumer lag в Kafka
- health check `/healthz` отвечает медленно

## Быстрая диагностика

1. открыть Grafana dashboard `api-overview`
2. проверить p99 по route `/api/v1/users`
3. сравнить current RPS и baseline RPS
4. проверить последние deploy events

Команда для быстрой проверки:

    curl -fsS http://localhost:8080/healthz
    kubectl get pods -n production
    kubectl logs deploy/api --tail=100 | grep -i timeout

Если API отвечает, но latency остаётся высокой, проверить PostgreSQL и Redis.
Если upstream недоступен, а retry budget исчерпан, отключить проблемный provider через feature flag.

## Rollback

- [ ] проверить текущий image tag
- [ ] запустить `kubectl rollout undo deployment/api`
- [ ] дождаться Ready у всех pod
- [ ] убедиться, что error rate вернулся к baseline

> не выполнять rollback во время активной миграции схемы

## Escalation

| Уровень | Условие | Действие |
|---|---|---|
| SEV-2 | p95 > 2s | позвать on-call SRE |
| SEV-1 | API недоступен > 5m | открыть incident bridge |
