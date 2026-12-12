---
id: f3c1aa16-8c1c-510d-8f71-89f00d29e65b
type: semantic
created: "2026-03-09T09:00:00Z"
modified: "2026-03-16T09:00:00Z"
namespace: _semantic/constraints
title: Paper passenger manifest retention
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Paper passenger manifest retention
  entity_type: constraint
  entity_id: C-004
  statements:
    - The purser shall keep the paper passenger manifest for ninety days after each crossing.
  constraint_type: organizational
  hardness: soft
  status: superseded
  scope:
    - PS.2
  authority: Company standing instruction 12
  exception_path: Approval of the operations manager.
  verification:
    - records audit
  successors:
    - C-002
---

# Paper passenger manifest retention

The purser shall keep the paper passenger manifest for ninety days after each crossing.

Authority: Company standing instruction 12
