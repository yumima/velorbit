class_name GroupNewInvitation
extends PanelContainer
## During a ride that lost its group: another invitation, as from an organizer whose velo^orbit
## started again. The ride goes on and joins theirs (R435).

var card: GroupJoinCard = GroupJoinCard.new()


func _init() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.title = tr("Got a new invitation?")
	add_child(card)
	hide()


## Shows it in a ride's window (`compact`) while `status` (`OrqwaApp.group_status()`) allows it.
func show_status(status: Dictionary, compact: bool) -> void:
	visible = compact and status.get("can_join_anew", false)
