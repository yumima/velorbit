class_name RideSummaryDialog
extends AcceptDialog
## A quick summary over the finished ride (R113), with a line on its place in the rider's week
## (R124) and its times on the rider's segments (R304), which a card at the finish may not have
## had time to tell, and its Upload menu right away (R358); charts stay in its details.

signal closed
signal details_requested(path: String)

const KM_PER_MILE: float = 1.609344
const METERS_PER_FOOT: float = 0.3048

var _orqwa: OrqwaApp
var _path: String = ""
## Whose ride it is: over a group's lobby, riders can be switched meanwhile.
var _rider: String = ""
var _name: String = ""
var _title: EditableTitle = EditableTitle.new(tr("Rename the ride"))
var _stats: ReflowGrid = ReflowGrid.new()
var _power_records: PowerRecordBadges = PowerRecordBadges.new()
var _assisted: Label = Label.new()
var _segments: VBoxContainer = VBoxContainer.new()
var _recap: RideRecap = RideRecap.new()
var _confirm_discard: ConfirmationDialog = ConfirmationDialog.new()
var _upload: UploadMenu = UploadMenu.new()
var _upload_status: Label = Label.new()
var _pictures: RidePictures = RidePictures.new()
## Where the ride went, `{platform: url}`, kept up to date while the summary shows.
var _uploads: Dictionary = {}
var _discard_button: Button
## What Done does besides keeping the ride (R427), as the rider last left it.
var _save_pictures: CheckBox = CheckBox.new()
var _to_strava: CheckBox = CheckBox.new()
var _offers_strava: bool = false


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_upload.bind(orqwa, _upload_ride)
	_orqwa.upload_finished.connect(_on_upload_finished)
	# Deferred: the new rider is the active one only after the signal.
	_orqwa.profile_changed.connect(_on_rider_changed, CONNECT_DEFERRED)
	var after: Dictionary = _orqwa.after_ride()
	var pictures: bool = after["pictures"]
	var strava: bool = after["strava"]
	_save_pictures.button_pressed = pictures
	_to_strava.button_pressed = strava
	for box: CheckBox in [_save_pictures, _to_strava]:
		box.toggled.connect(func(_on: bool) -> void: _remember_choices())


func _ready() -> void:
	theme = UiTheme.build()
	title = tr("Ride summary")
	ok_button_text = tr("Done")
	min_size = Vector2i(560, 300)
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 24)
	rows.add_child(_title)
	_assisted.text = tr("Assisted group ride · speed records excluded")
	_assisted.add_theme_color_override("font_color", UiTheme.MUTED)
	_assisted.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_assisted.custom_minimum_size.x = 480
	rows.add_child(_assisted)
	_title.edit_finished.connect(_rename)
	rows.add_child(_recap)
	_stats.max_columns = 3
	_stats.add_theme_constant_override("h_separation", 32)
	_stats.add_theme_constant_override("v_separation", 20)
	rows.add_child(_stats)
	_segments.add_theme_constant_override("separation", 4)
	rows.add_child(_segments)
	rows.add_child(_power_records)
	_pictures.status.connect(_show_upload_status)
	rows.add_child(_pictures)
	_save_pictures.text = tr("Save the pictures to Downloads on Done")
	# Close together above the button, so a small window shows both without scrolling.
	var ticks: VBoxContainer = VBoxContainer.new()
	ticks.add_theme_constant_override("separation", 0)
	ticks.add_child(_save_pictures)
	ticks.add_child(_to_strava)
	rows.add_child(ticks)
	var upload_row: HBoxContainer = HBoxContainer.new()
	upload_row.add_theme_constant_override("separation", 12)
	_upload.text = tr("Upload")
	upload_row.add_child(_upload)
	_upload_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_upload_status.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_upload_status.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	upload_row.add_child(_upload_status)
	_upload.status.connect(_show_upload_status)
	_upload.using_ride.connect(_rename)
	_upload.upload_started.connect(func(_platform: String) -> void: _uploading())
	_upload.upload_started.connect(func(_platform: String) -> void: _show_strava())
	_upload.guide_closed.connect(_show_strava)
	rows.add_child(upload_row)
	# Done may first help with Strava's page, over this dialog.
	dialog_hide_on_ok = false
	add_child(rows)
	_discard_button = add_button(tr("Discard ride"), true, "discard")
	UiTheme.danger_button(_discard_button)
	add_button(tr("View details"), false, "details")
	custom_action.connect(_on_action)
	confirmed.connect(_keep)
	canceled.connect(_cancel)
	_confirm_discard.theme = theme
	_confirm_discard.title = tr("Discard ride?")
	_confirm_discard.dialog_text = tr("The ride and its FIT file are deleted.")
	_confirm_discard.ok_button_text = tr("Discard ride")
	UiTheme.danger_button(_confirm_discard.get_ok_button())
	_confirm_discard.confirmed.connect(_discard)
	add_child(_confirm_discard)


## Opens the saved ride in the rider's units, omitting sensor figures it did not record.
func open(path: String) -> void:
	_path = path
	_rider = _orqwa.profile().get("id", "")
	for ride: Dictionary in _orqwa.history():
		if ride["path"] != path:
			continue
		_show_ride(ride)
		return


func _show_ride(ride: Dictionary) -> void:
	_upload_status.text = ""
	_uploads = ride.get("uploads", {})
	_discard_button.disabled = not _uploads.is_empty()
	_discard_button.tooltip_text = ""
	var ride_name: String = ride["name"]
	_name = ride_name
	_title.text = ride_name
	var start: int = ride["start_unix_s"]
	_title.placeholder_text = (
		"%s · %s" % [ride["route"], UiTheme.date(start).get_slice(",", 0).rsplit(" ", true, 1)[0]]
	)
	_recap.show_ride(_orqwa, _path)
	_fill_stats(ride)
	_power_records.show_ride(ride)
	var assisted: bool = ride.get("assisted", false)
	var simulated: bool = ride.get("simulated", false)
	_assisted.text = tr("Assisted group ride · speed records excluded")
	if simulated:
		_assisted.text = tr("Simulated ride · no records")
	elif ride.get("trainer_short", false):
		_assisted.text = tr("Trainer could not brake the gear · speed records excluded")
	_assisted.visible = assisted or simulated
	var segments: Array = ride.get("segments", [])
	_fill_segments(segments)
	_pictures.show_ride(_orqwa, _path, _ride_title())
	_save_pictures.visible = _pictures.visible
	# Invented kilometres have no place among real ones.
	_offers_strava = not simulated
	_show_strava()
	var height: int = 470 if _power_records.visible else 390
	height += 150 if _pictures.visible else 0
	height += 35 if _to_strava.visible else 0
	height += (40 if _recap.visible else 0) + (40 if _assisted.visible else 0)
	if not segments.is_empty():
		height += 40 + 28 * segments.size()
	UiScale.popup(self, Vector2i(640, height))
	get_ok_button().grab_focus()


## The ride's time and average power on each segment it rode, a ★ where it is the rider's best.
func _fill_segments(segments: Array) -> void:
	for child: Node in _segments.get_children():
		_segments.remove_child(child)
		child.queue_free()
	_segments.visible = not segments.is_empty()
	if segments.is_empty():
		return
	_segments.add_child(UiTheme.caption(tr("Segments")))
	for segment: Dictionary in segments:
		var row: HBoxContainer = HBoxContainer.new()
		row.add_theme_constant_override("separation", 16)
		var name_label: Label = Label.new()
		# The rider's own name for it, never translated.
		name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		name_label.text = segment["name"]
		name_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		row.add_child(name_label)
		var time: Label = Label.new()
		time.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		var time_s: float = segment["time_s"]
		var record: bool = segment["record"]
		time.text = UiTheme.duration(time_s)
		if segment["avg_power"] != null:
			var power: float = segment["avg_power"]
			time.text += " · %d W" % roundi(power)
		time.text += "  ★" if record else ""
		if record:
			time.add_theme_color_override("font_color", UiTheme.as_text(UiTheme.SEGMENT_COLOR))
		row.add_child(time)
		_segments.add_child(row)


func _fill_stats(ride: Dictionary) -> void:
	for child: Node in _stats.get_children():
		_stats.remove_child(child)
		child.queue_free()
	var imperial: bool = _orqwa.profile().get("units", "metric") == "imperial"
	var distance_km: float = ride["distance_m"] / 1000.0
	var gain_m: float = ride["elevation_gain_m"]
	var elapsed_s: float = ride["elapsed_s"]
	_stat(tr("Time"), UiTheme.duration(elapsed_s))
	_stat(
		tr("Distance"),
		("%.1f mi" % (distance_km / KM_PER_MILE)) if imperial else "%.1f km" % distance_km
	)
	_stat(
		tr("Climbing"),
		("%d ft" % roundi(gain_m / METERS_PER_FOOT)) if imperial else "%d m" % roundi(gain_m)
	)
	if ride["avg_power"] != null:
		var watts: float = ride["avg_power"]
		_stat(tr("Avg power"), "%d W" % roundi(watts))
	if ride["avg_heart_rate"] != null:
		var bpm: float = ride["avg_heart_rate"]
		_stat(tr("Avg heart rate"), "%d bpm" % roundi(bpm))
	if ride["avg_cadence"] != null:
		var rpm: float = ride["avg_cadence"]
		_stat(tr("Avg cadence"), "%d rpm" % roundi(rpm))


func _stat(caption: String, text: String) -> void:
	var cell: VBoxContainer = VBoxContainer.new()
	cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cell.add_child(UiTheme.caption(caption))
	var value: Label = UiTheme.value(28)
	value.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	value.text = text
	cell.add_child(value)
	_stats.add_child(cell)


## The ride for the Upload menu (R358).
func _upload_ride() -> Dictionary:
	if _path.is_empty():
		return {}
	return {
		"path": _path,
		"name": _name,
		"title": _ride_title(),
		"uploads": _uploads,
	}


## What the ride goes by elsewhere: the rider's name for it, else its route and date.
func _ride_title() -> String:
	return _name if not _name.is_empty() else _title.placeholder_text


## Going up to a platform, the ride is kept: discarding it here would leave it there alone.
func _uploading() -> void:
	_discard_button.disabled = true
	_discard_button.tooltip_text = tr("It is uploaded or on its way: delete it there first.")


func _on_upload_finished(path: String, platform: String, url: String) -> void:
	if path == _path:
		_uploads[platform] = url
		_uploading()


func _show_upload_status(text: String, color: Color) -> void:
	# Already in the rider's language, or the platform's own words.
	_upload_status.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_upload_status.text = text
	_upload_status.add_theme_color_override("font_color", color)


func _rename() -> void:
	if _save_name():
		_pictures.set_title(_ride_title())
		# The card says the ride's name: drawn again with the new one.
		var path: String = _path
		await RideCard.refresh(_orqwa, get_tree(), path)
		if path == _path:
			_pictures.show_ride(_orqwa, _path, _ride_title())


## Gives the ride the name typed; false if it had it already.
func _save_name() -> bool:
	var new_name: String = _title.text.strip_edges()
	if new_name == _name or not _orqwa.rename_ride(_path, new_name):
		return false
	_name = new_name
	return true


func _on_action(action: StringName) -> void:
	if action == &"discard":
		_confirm_discard.popup_centered()
	elif action == &"details":
		_rename()
		_orqwa.accept_continuation(_path)
		hide()
		details_requested.emit(_path)


## Another ride starts, as a group's does for everyone at once (R427): keeps this one as Done
## does, but opens no browser over the new ride.
func finish_now() -> void:
	if not visible:
		return
	_save_name()
	var ride: Dictionary = _upload_ride()
	_orqwa.accept_continuation(_path)
	_confirm_discard.hide()
	hide()
	_upload.close_guide()
	if not _is_riders():
		return
	var pictures: bool = _save_pictures.button_pressed
	var path: String = ride["path"]
	await RideCard.refresh(_orqwa, get_tree(), path)
	AfterRide.keep(_orqwa, ride, pictures)


func _keep() -> void:
	var path: String = _path
	get_ok_button().disabled = true
	await _rename()
	get_ok_button().disabled = false
	# A group's next ride may have started while the card was drawn again.
	if not visible or _path != path:
		return
	if _is_riders():
		var strava: bool = _offers_strava and _to_strava.button_pressed
		if not await AfterRide.done(_orqwa, _upload, _save_pictures.button_pressed, strava):
			# The menu says why; Done then closes without it.
			_offers_strava = false
			_show_strava()
			return
		if not visible or _path != path:
			return
	_close()


## The ride is saved; what else Done does is the business of the rider who left.
func _on_rider_changed() -> void:
	if visible and not _is_riders():
		_upload.close_guide()
		_confirm_discard.hide()
		hide()


## Whether the rider whose ride it is still is the one riding here: the accounts are theirs.
func _is_riders() -> bool:
	var id: String = _orqwa.profile().get("id", "")
	return id == _rider


## Strava's tick is about its upload page, or with the rider's account about the pictures only, as
## the ride goes up by itself (R432). It goes once the ride has been there.
func _show_strava() -> void:
	var guided: bool = _upload.needs_guide()
	_to_strava.visible = (
		_offers_strava and (guided or (_upload.uploads_to_strava() and _pictures.visible))
	)
	if guided:
		_to_strava.text = tr("Upload to Strava on Done")
		_to_strava.tooltip_text = tr(
			"Opens Strava's upload page with the ride ready to add. Connect Strava to upload without it."
		)
	else:
		_to_strava.text = tr("Add the pictures on Strava after the upload")
		_to_strava.tooltip_text = tr(
			"Opens the ride on Strava and the pictures' folder. Strava takes no pictures from other apps."
		)


func _remember_choices() -> void:
	_orqwa.set_after_ride(_save_pictures.button_pressed, _to_strava.button_pressed)


func _discard() -> void:
	if _orqwa.delete_ride(_path):
		_close()


func _close() -> void:
	_orqwa.accept_continuation(_path)
	hide()
	closed.emit()


func _cancel() -> void:
	_rename()
	_close()
