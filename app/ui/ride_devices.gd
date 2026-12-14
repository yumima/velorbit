class_name RideDevices
extends VBoxContainer
## The ride settings' Devices tab: the start page's Devices tab itself, lent for the ride, so the
## rider chooses, searches, reconnects (R69) and sets up devices as before it (R390). Its
## Scan for devices reconnects those that dropped first: a strap that dropped while the rider was
## off the bike, or one not found at start.


func _init() -> void:
	# Deferred: a node cannot move while its new parent's visibility is being told.
	visibility_changed.connect(func() -> void: _borrow.call_deferred())


## Takes the start page's Devices tab as this tab opens, until the start page shows again and
## takes it back.
func _borrow() -> void:
	if not is_visible_in_tree():
		return
	var devices: DevicesTab = get_tree().get_first_node_in_group(DevicesTab.GROUP) as DevicesTab
	if devices == null or devices.get_parent() == self:
		return
	# Coming into view here, the tab scans and shows the bike as it does on the start page.
	devices.reparent(self, false)
