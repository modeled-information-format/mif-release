---
id: 53b8ae17-8c3b-5e32-ab4f-04fe9fd3652e
type: semantic
created: "2026-03-09T09:00:00Z"
modified: "2026-05-06T09:00:00Z"
namespace: _semantic/constraints
title: Fare display at the point of sale
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Fare display at the point of sale
  entity_type: constraint
  entity_id: C-003
  statements:
    - "The ticket office shall show the full fare, including harbour dues, before payment is taken."
  constraint_type: regulatory
  hardness: hard
  status: proposed
  scope:
    - PS.1
    - PS.2
  authority: "Invented Passenger Fares Order, article 2"
  exception_path: None.
  verification:
    - ticket office inspection
---

# Fare display at the point of sale

The ticket office shall show the full fare, including harbour dues, before payment is taken.

Authority: Invented Passenger Fares Order, article 2
