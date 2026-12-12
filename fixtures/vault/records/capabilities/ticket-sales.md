---
id: 12132760-98b9-5625-a402-9727301f6e95
type: semantic
created: "2026-03-02T09:00:00Z"
modified: "2026-03-16T09:00:00Z"
namespace: _semantic/business-architecture/capabilities
title: Ticket Sales
tags:
  - capability
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Ticket Sales
  entity_type: business-capability
  entity_id: PS.1
  level: 2
  parent_id: PS
  definition: Sell tickets for crossings at the quay and in advance.
  outcome: Each passenger holds a valid ticket before boarding.
  tier: core
  status: active
  includes:
    - Quay ticket office
    - Advance booking
---

# Ticket Sales

Sell tickets for crossings at the quay and in advance.

Outcome: Each passenger holds a valid ticket before boarding.
