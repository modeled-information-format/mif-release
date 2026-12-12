# A sample rule that reads the policy data of the fixture release: the hard
# constraints, by notation, that bind a capability given by its notation.
package sample

import rego.v1

model := data.brindlemoor.model

hard_constraints_on[notation] := names if {
	some capability in model.records
	capability.type == "business-capability"
	notation := capability.notation
	names := sort([constraint.notation |
		some key in model.bound[capability.key]
		constraint := model.records[key]
		constraint.hardness == "hard"
	])
}
