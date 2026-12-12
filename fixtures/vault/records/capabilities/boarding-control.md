---
id: dad01100-c2d0-5d5b-bdf4-0d5f3dbb4079
type: semantic
created: "2026-03-02T09:00:00Z"
modified: "2026-03-16T09:00:00Z"
namespace: _semantic/business-architecture/capabilities
title: Boarding Control
tags:
  - capability
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Boarding Control
  entity_type: business-capability
  entity_id: PS.2
  level: 2
  parent_id: PS
  definition: Count and admit passengers at the gangway.
  outcome: No vessel sails over its passenger limit.
  tier: enabling
  status: retiring
  includes:
    - Gangway count
    - Passenger limit checks
  former_ids:
    - VO.3
---

# Boarding Control

Count and admit passengers at the gangway.

Outcome: No vessel sails over its passenger limit.
