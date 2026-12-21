class_name ProfileTab
extends VBoxContainer
## The riders (R22): one card per rider, the active one marked, each a line of key figures
## that unfolds to the rider's whole setup in three columns: settings, power zones and
## heart-rate zones (#191, #194), and under them the rider's accounts on training platforms
## (R29). Riders can be deleted, all but the last. Switching riders also switches the
## interface language (R24). Under the riders, the active rider's bikes (R376): each drawn in
## its colour, the one ridden marked.

## The active rider changed (figures, units, language, HUD or bike).
signal profile_changed

var _orqwa: OrqwaApp
var _cards: VBoxContainer = VBoxContainer.new()
var _add_button: Button = Button.new()
var _copy_dialog: CopyRiderDialog = CopyRiderDialog.new()
var _dialog: ProfileDialog = ProfileDialog.new()
var _account_dialog: AccountDialog = AccountDialog.new()
var _confirm_delete: ConfirmationDialog = ConfirmationDialog.new()
## The rider the confirmation asks about.
var _deleting: String = ""
## The riders unfolded, by id; kept across refreshes.
var _unfolded: Dictionary[String, bool] = {}
var _bikes: HFlowContainer = HFlowContainer.new()
var _bikes_heading: Label = Label.new()
var _bike_dialog: BikeDialog = BikeDialog.new()
var _confirm_bike_delete: ConfirmationDialog = ConfirmationDialog.new()
## The bike the confirmation asks about.
var _deleting_bike: String = ""


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_account_dialog.bind(orqwa)
	_copy_dialog.bind(orqwa)
	_orqwa.account_connected.connect(
		func(_rider: String, _platform: String, _label: String) -> void: refresh()
	)
	refresh()


## Lists the riders with the active one marked and their figures.
func refresh() -> void:
	var active: Dictionary = _orqwa.profile()
	var language: String = active.get("language", "")
	apply_language(language)
	var active_id: String = active.get("id", "")
	_show_riders(_orqwa.profiles(), active_id)
	_bikes_heading.text = tr("%s's bikes") % active.get("name", "")
	var units: String = active.get("units", "metric")
	_show_bikes(_orqwa.bikes(), units == "imperial")


## Switches the interface to a rider's language; "" follows the system.
static func apply_language(code: String) -> void:
	var locale: String = code if not code.is_empty() else OS.get_locale_language()
	if TranslationServer.get_locale() != locale:
		TranslationServer.set_locale(locale)


func _init() -> void:
	add_theme_constant_override("separation", 16)
	var row: HBoxContainer = HBoxContainer.new()
	var heading: Label = Label.new()
	heading.text = tr("Riders")
	heading.add_theme_font_size_override("font_size", 22)
	heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(heading)
	var copy: Button = Button.new()
	copy.text = tr("Copy between devices…")
	copy.icon = UiIcons.texture("phone")
	copy.tooltip_text = tr("Get this rider and their bikes from another device, or send them")
	copy.focus_mode = Control.FOCUS_NONE
	copy.pressed.connect(_copy_dialog.open)
	row.add_child(copy)
	_add_button.icon = UiIcons.texture("plus")
	_add_button.tooltip_text = tr("New rider…")
	_add_button.focus_mode = Control.FOCUS_NONE
	_add_button.pressed.connect(func() -> void: _dialog.edit({}, OrqwaApp.hud_default_layout()))
	row.add_child(_add_button)
	add_child(row)
	_cards.add_theme_constant_override("separation", 12)
	var content: VBoxContainer = VBoxContainer.new()
	content.add_theme_constant_override("separation", 16)
	content.add_child(_cards)
	var bikes_row: HBoxContainer = HBoxContainer.new()
	# Riders' names are never translated.
	_bikes_heading.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_bikes_heading.add_theme_font_size_override("font_size", 22)
	_bikes_heading.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bikes_row.add_child(_bikes_heading)
	var add_bike: Button = Button.new()
	add_bike.icon = UiIcons.texture("plus")
	add_bike.tooltip_text = tr("New bike…")
	add_bike.focus_mode = Control.FOCUS_NONE
	add_bike.pressed.connect(_edit_bike.bind({}))
	bikes_row.add_child(add_bike)
	content.add_child(bikes_row)
	_bikes.add_theme_constant_override("h_separation", 12)
	_bikes.add_theme_constant_override("v_separation", 12)
	content.add_child(_bikes)
	# An unfolded rider is taller than a small window (R94).
	var scroll: ScrollContainer = UiTheme.scrolling(content)
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(scroll)
	add_child(_dialog)
	_dialog.profile_confirmed.connect(_on_profile_confirmed)
	add_child(_account_dialog)
	add_child(_copy_dialog)
	_copy_dialog.riders_changed.connect(
		func() -> void:
			refresh()
			profile_changed.emit()
	)
	_confirm_delete.title = tr("Delete rider?")
	_confirm_delete.ok_button_text = tr("Delete")
	UiTheme.danger_button(_confirm_delete.get_ok_button())
	# The text holds the rider's name, which is never translated.
	_confirm_delete.get_label().auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_confirm_delete.confirmed.connect(_delete)
	add_child(_confirm_delete)
	add_child(_bike_dialog)
	_bike_dialog.bike_confirmed.connect(_on_bike_confirmed)
	_confirm_bike_delete.title = tr("Delete bike?")
	_confirm_bike_delete.ok_button_text = tr("Delete")
	UiTheme.danger_button(_confirm_bike_delete.get_ok_button())
	_confirm_bike_delete.get_label().auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_confirm_bike_delete.confirmed.connect(_delete_bike)
	add_child(_confirm_bike_delete)


## A card per bike (as `OrqwaApp.bikes()` lists them), weights in pounds if `imperial`.
func _show_bikes(bikes: Array, imperial: bool) -> void:
	for child: Node in _bikes.get_children():
		_bikes.remove_child(child)
		child.queue_free()
	for bike: Dictionary in bikes:
		_bikes.add_child(_bike_card(bike, imperial, bikes.size() > 1))


## One bike: its drawing, name, make, type, weight and gearing, and the way to ride, edit or
## delete it.
func _bike_card(bike: Dictionary, imperial: bool, deletable: bool) -> PanelContainer:
	var id: String = bike.get("id", "")
	var active: bool = bike.get("active", false)
	var card: PanelContainer = PanelContainer.new()
	var box: StyleBoxFlat = UiTheme.panel()
	if active:
		box.border_color = Color(UiTheme.ACCENT, 0.8)
		box.set_border_width_all(2)
	card.add_theme_stylebox_override("panel", box)
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 6)
	card.add_child(rows)
	var drawing: BikeDrawing = BikeDrawing.new()
	drawing.custom_minimum_size = Vector2(260, 150)
	drawing.bike = bike
	rows.add_child(drawing)
	var bike_name: Label = Label.new()
	bike_name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	bike_name.text = bike.get("name", "")
	bike_name.add_theme_font_size_override("font_size", 18)
	rows.add_child(bike_name)
	var details: Label = Label.new()
	details.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	details.text = _bike_details(bike, imperial)
	details.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(details)
	var gearing: Label = Label.new()
	gearing.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	gearing.text = BikeDialog.gearing_text(bike)
	gearing.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(gearing)
	var line: HBoxContainer = HBoxContainer.new()
	line.add_theme_constant_override("separation", 8)
	if active:
		var chip: PanelContainer = PanelContainer.new()
		chip.add_theme_stylebox_override("panel", UiTheme.button_chip())
		var chip_label: Label = Label.new()
		chip_label.text = tr("Riding")
		chip.add_child(chip_label)
		line.add_child(chip)
	else:
		var ride: Button = Button.new()
		ride.text = tr("Ride")
		ride.tooltip_text = tr("Ride this bike")
		ride.focus_mode = Control.FOCUS_NONE
		ride.pressed.connect(_use_bike.bind(id))
		line.add_child(ride)
	var spacer: Control = Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(spacer)
	var edit: Button = Button.new()
	edit.icon = UiIcons.texture("pencil")
	edit.tooltip_text = tr("Edit…")
	edit.focus_mode = Control.FOCUS_NONE
	edit.pressed.connect(_edit_bike.bind(bike))
	line.add_child(edit)
	var delete: Button = Button.new()
	delete.icon = UiIcons.texture("bin")
	delete.disabled = not deletable
	delete.tooltip_text = tr("Delete bike") if deletable else tr("A rider keeps at least one bike")
	delete.focus_mode = Control.FOCUS_NONE
	delete.pressed.connect(_ask_delete_bike.bind(id, bike.get("name", "")))
	UiTheme.danger_button(delete)
	line.add_child(delete)
	rows.add_child(line)
	return card


## Make, type and weight on a line.
func _bike_details(bike: Dictionary, imperial: bool) -> String:
	var parts: PackedStringArray = []
	var brand: String = bike.get("brand", "")
	if not brand.is_empty():
		parts.append(brand)
	var kind: String = bike.get("kind", "road")
	var kind_name: String = BikeDialog.KINDS.get(kind, kind)
	parts.append(tr(kind_name))
	var mass: float = bike.get("mass_kg", 0.0)
	parts.append("%.1f lb" % (mass * 2.20462) if imperial else "%.1f kg" % mass)
	return "  ·  ".join(parts)


func _edit_bike(bike: Dictionary) -> void:
	var units: String = _orqwa.profile().get("units", "metric")
	_bike_dialog.edit(bike, _orqwa.bike_choices(), units == "imperial")


## Bikes change the course times estimated, so the start page hears of it.
func _on_bike_confirmed(id: String, bike: Dictionary) -> void:
	_orqwa.save_bike(id, bike)
	refresh()
	profile_changed.emit()


func _use_bike(id: String) -> void:
	_orqwa.use_bike(id)
	refresh()
	profile_changed.emit()


func _ask_delete_bike(id: String, bike_name: String) -> void:
	_deleting_bike = id
	_confirm_bike_delete.dialog_text = tr("“%s” is deleted. Your rides on it stay.") % bike_name
	_confirm_bike_delete.popup_centered()


func _delete_bike() -> void:
	_orqwa.delete_bike(_deleting_bike)
	refresh()
	profile_changed.emit()


## Builds a card per rider (dictionaries as `OrqwaApp.profile()` gives them).
func _show_riders(riders: Array, active_id: String) -> void:
	for child: Node in _cards.get_children():
		_cards.remove_child(child)
		# Not free(): a card's own Use or chevron button is still emitting its pressed signal.
		child.queue_free()
	for rider: Dictionary in riders:
		var id: String = rider.get("id", "")
		_cards.add_child(_card(rider, id == active_id, riders.size() > 1))


## One rider: badge, name and key figures on a line, the way to use, edit or delete them,
## and the whole setup under it when unfolded.
func _card(rider: Dictionary, active: bool, deletable: bool) -> PanelContainer:
	var id: String = rider.get("id", "")
	var card: PanelContainer = PanelContainer.new()
	var box: StyleBoxFlat = UiTheme.panel()
	if active:
		box.border_color = Color(UiTheme.ACCENT, 0.8)
		box.set_border_width_all(2)
	card.add_theme_stylebox_override("panel", box)
	var rows: VBoxContainer = VBoxContainer.new()
	rows.add_theme_constant_override("separation", 14)
	card.add_child(rows)

	var line: HBoxContainer = HBoxContainer.new()
	line.add_theme_constant_override("separation", 12)
	var rider_name: String = rider.get("name", "")
	line.add_child(UiTheme.initial(rider_name, 44))
	var titles: VBoxContainer = VBoxContainer.new()
	titles.add_theme_constant_override("separation", 0)
	titles.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	titles.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var name_label: Label = Label.new()
	name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	name_label.text = rider_name
	name_label.add_theme_font_size_override("font_size", 20)
	titles.add_child(name_label)
	var figures: Label = Label.new()
	figures.text = _key_figures(rider)
	figures.add_theme_color_override("font_color", UiTheme.MUTED)
	titles.add_child(figures)
	line.add_child(titles)
	if active:
		var chip: PanelContainer = PanelContainer.new()
		chip.add_theme_stylebox_override("panel", UiTheme.button_chip())
		chip.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		var chip_label: Label = Label.new()
		chip_label.text = tr("Active")
		chip.add_child(chip_label)
		line.add_child(chip)
	else:
		var use: Button = Button.new()
		use.text = tr("Use")
		use.tooltip_text = tr("Ride as this rider")
		use.focus_mode = Control.FOCUS_NONE
		use.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		use.pressed.connect(_use.bind(id))
		line.add_child(use)
	var edit: Button = Button.new()
	edit.icon = UiIcons.texture("pencil")
	edit.tooltip_text = tr("Edit…")
	edit.focus_mode = Control.FOCUS_NONE
	edit.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	edit.pressed.connect(_edit.bind(id))
	line.add_child(edit)
	var delete: Button = Button.new()
	delete.icon = UiIcons.texture("bin")
	# There is always a rider to ride as.
	delete.disabled = not deletable
	delete.tooltip_text = (
		tr("Delete rider") if deletable else tr("The only rider cannot be deleted")
	)
	delete.focus_mode = Control.FOCUS_NONE
	delete.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	delete.pressed.connect(_ask_delete.bind(id, rider_name))
	UiTheme.danger_button(delete)
	line.add_child(delete)
	var unfolded: bool = _unfolded.get(id, false)
	var fold: Button = Button.new()
	fold.icon = UiIcons.texture("up" if unfolded else "down")
	fold.tooltip_text = tr("Fewer") if unfolded else tr("All settings")
	fold.focus_mode = Control.FOCUS_NONE
	fold.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	fold.pressed.connect(_toggle.bind(id))
	line.add_child(fold)
	rows.add_child(line)

	if unfolded:
		# Side by side as far as they fit, the zones under the settings in a small window (R94).
		var columns: ReflowGrid = ReflowGrid.new()
		columns.max_columns = 3
		columns.add_theme_constant_override("h_separation", 32)
		columns.add_theme_constant_override("v_separation", 16)
		var settings: GridContainer = GridContainer.new()
		settings.columns = 2
		settings.add_theme_constant_override("h_separation", 24)
		settings.add_theme_constant_override("v_separation", 8)
		settings.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for row: Array in _setting_rows(rider):
			var caption: String = row[0]
			settings.add_child(UiTheme.caption(caption))
			var value: Label = Label.new()
			var text: String = row[1]
			var translated: bool = row.size() < 3 or row[2]
			value.auto_translate_mode = (
				Node.AUTO_TRANSLATE_MODE_INHERIT
				if translated
				else Node.AUTO_TRANSLATE_MODE_DISABLED
			)
			value.text = tr(text) if translated else text
			settings.add_child(value)
		columns.add_child(settings)
		_show_zones(columns, rider)
		rows.add_child(columns)
		var accounts: Array = _orqwa.accounts(id) if _orqwa != null else []
		rows.add_child(_account_section(id, accounts))
	return card


## Rider `id`'s connected apps (R29, R336), as `OrqwaApp.accounts()` gives them: who is
## connected where, whether kept rides go up by themselves (R60), an account whose sign-in
## the platform turned down, and the way to connect, reconnect or disconnect each.
func _account_section(id: String, accounts: Array) -> VBoxContainer:
	var section: VBoxContainer = VBoxContainer.new()
	section.add_theme_constant_override("separation", 6)
	section.add_child(UiTheme.caption(tr("Connected apps")))
	for account: Dictionary in accounts:
		var row: HBoxContainer = HBoxContainer.new()
		row.add_theme_constant_override("separation", 12)
		var platform: String = account.get("platform", "")
		var platform_name: Label = Label.new()
		platform_name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		var platform_text: String = account.get("name", "")
		platform_name.text = platform_text
		platform_name.custom_minimum_size = Vector2(150, 0)
		row.add_child(platform_name)
		var label: String = account.get("label", "")
		var status: Label = Label.new()
		# Holds the name the platform knows the rider by.
		status.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		var reconnect: bool = account.get("needs_reconnect", false)
		status.text = tr("Not connected") if label.is_empty() else tr("Connected as %s") % label
		status.add_theme_color_override("font_color", UiTheme.MUTED)
		if reconnect and not label.is_empty():
			status.text = tr("Sign-in expired: connect %s again") % platform_text
			status.add_theme_color_override("font_color", UiTheme.WARNING_TEXT)
		status.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(status)
		if not label.is_empty():
			var automatic: CheckBox = CheckBox.new()
			automatic.text = tr("Upload automatically")
			automatic.tooltip_text = tr(
				"Rides you keep with Done on their summary go up by themselves"
			)
			automatic.focus_mode = Control.FOCUS_NONE
			automatic.button_pressed = account.get("auto_upload", false)
			automatic.toggled.connect(_set_auto_upload.bind(id, platform))
			row.add_child(automatic)
		var button: Button = Button.new()
		button.focus_mode = Control.FOCUS_NONE
		if reconnect and not label.is_empty():
			var again: Button = Button.new()
			again.focus_mode = Control.FOCUS_NONE
			again.text = tr("Reconnect…")
			again.pressed.connect(_account_dialog.open.bind(id, account))
			row.add_child(again)
		if label.is_empty():
			button.text = tr("Connect…")
			button.pressed.connect(_account_dialog.open.bind(id, account))
		else:
			button.text = tr("Disconnect")
			button.pressed.connect(_disconnect.bind(id, platform))
		row.add_child(button)
		section.add_child(row)
	return section


## The line under the name: FTP and W/kg, weight, maximum heart rate.
func _key_figures(rider: Dictionary) -> String:
	var imperial: bool = rider.get("units", "metric") == "imperial"
	var weight: float = rider.get("rider_mass_kg", 0.0)
	var ftp: float = rider.get("ftp_w", 0.0)
	var max_hr: float = rider.get("max_heart_rate_bpm", 0.0)
	var mass: String = "%.1f lb" % (weight * 2.20462) if imperial else "%.1f kg" % weight
	return (
		"%d W  ·  %.1f W/kg  ·  %s  ·  %d bpm"
		% [roundi(ftp), ftp / maxf(weight, 1.0), mass, roundi(max_hr)]
	)


## Everything the dialog has, as `[caption, value]` rows (#194), and the bike ridden, its name
## as `[caption, name, false]` (not translated); the HUD only as default or custom, its metrics
## would make the column far too long.
func _setting_rows(rider: Dictionary) -> Array[Array]:
	var imperial: bool = rider.get("units", "metric") == "imperial"
	var weight: float = rider.get("rider_mass_kg", 0.0)
	var ftp: float = rider.get("ftp_w", 0.0)
	var max_hr: float = rider.get("max_heart_rate_bpm", 0.0)
	var mass: String = "%.1f lb" if imperial else "%.1f kg"
	var factor: float = 2.20462 if imperial else 1.0
	var language: String = tr("System language")
	var chosen: String = rider.get("language", "")
	for entry: Array in ProfileForm.LANGUAGES:
		var code: String = entry[0]
		var language_name: String = entry[1]
		if code == chosen and not code.is_empty():
			language = language_name
	var id: String = rider.get("id", "")
	var hud: PackedStringArray = (
		_orqwa.hud_layout_of(id, false) if _orqwa != null else OrqwaApp.hud_default_layout()
	)
	var custom_hud: bool = hud != OrqwaApp.hud_default_layout()
	var workout_hud: PackedStringArray = (
		_orqwa.hud_layout_of(id, true) if _orqwa != null else OrqwaApp.hud_default_layout()
	)
	var custom_workout_hud: bool = workout_hud != OrqwaApp.hud_default_layout()
	var rides_per_week: int = rider.get("rides_per_week", 0)
	# i18n-begin
	var rows: Array[Array] = [
		["Weight", mass % (weight * factor)],
		["FTP", "%d W  ·  %.1f W/kg" % [roundi(ftp), ftp / maxf(weight, 1.0)]],
		["Max heart rate", "%d bpm" % roundi(max_hr)],
		["Units", "Imperial (mi, lb)" if imperial else "Metric (km, kg)"],
		["Rider on the bike", "Male rider" if rider.get("avatar") == "male" else "Female rider"],
		["Ride map", "Dark" if rider.get("map_style") == "dark" else "Colored"],
		["Elevation colors", "By gradient" if rider.get("gradient_colours", false) else "Plain"],
		[
			"Voice",
			{"plain": "Plain facts", "off": "Off"}.get(
				rider.get("voice", "casual"), "Casual and cheering"
			),
		],
		["Language", language],
	]
	# i18n-end
	# The bike ridden; only the active rider's bikes are known here.
	if _orqwa != null and id == _orqwa.profile().get("id", ""):
		for bike: Dictionary in _orqwa.bikes():
			if bike.get("active", false):
				# Named by the rider: never translated.
				rows.insert(3, ["Bike", bike.get("name", ""), false])
	# i18n-begin
	rows.append(["Ride HUD", "Custom" if custom_hud else "Default"])
	rows.append(["Workout HUD", "Custom" if custom_workout_hud else "Default"])
	# i18n-end
	if rides_per_week > 0:
		rows.append(["Rides planned per week", "%d" % rides_per_week])
	return rows


## The rider's zones (#173) as a column each in `columns`, every zone with its colour, name
## and range: power zones 1–7 from the bounds as shares of FTP, heart-rate zones 1–5 from the
## maximum heart rate.
func _show_zones(columns: ReflowGrid, rider: Dictionary) -> void:
	var ftp: float = rider.get("ftp_w", 200.0)
	var max_hr: float = rider.get("max_heart_rate_bpm", 185.0)
	var power: PackedFloat64Array = rider.get("power_zones_pct", ZonesEditor.DEFAULT_POWER)
	var heart: PackedFloat64Array = rider.get("heart_rate_zones_pct", ZonesEditor.DEFAULT_HEART)
	if power.size() != ZonesEditor.DEFAULT_POWER.size():
		power = ZonesEditor.DEFAULT_POWER
	if heart.size() != ZonesEditor.DEFAULT_HEART.size():
		heart = ZonesEditor.DEFAULT_HEART
	columns.add_child(_zone_column(tr("Power zones"), UiTheme.POWER_ZONES, power, 0.0, ftp, "W"))
	columns.add_child(
		_zone_column(
			tr("Heart-rate zones"),
			UiTheme.HEART_RATE_ZONES,
			heart,
			ZonesEditor.HEART_FLOOR_PCT,
			max_hr,
			"bpm"
		)
	)


## A caption over a row per zone: `bounds` are the tops of all but the last zone in percent
## of `base`; the first zone starts at `floor_pct`, the last one is open at the top.
func _zone_column(
	caption: String,
	zones: Array[Array],
	bounds: PackedFloat64Array,
	floor_pct: float,
	base: float,
	unit: String
) -> VBoxContainer:
	var column: VBoxContainer = VBoxContainer.new()
	column.add_theme_constant_override("separation", 6)
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	column.add_child(UiTheme.caption(caption))
	var low_pct: float = floor_pct
	for i: int in range(zones.size()):
		var zone_name: String = zones[i][0]
		var color: Color = zones[i][1]
		var row: HBoxContainer = HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		var chip: ColorRect = ColorRect.new()
		chip.color = color
		chip.custom_minimum_size = Vector2(10, 10)
		chip.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(chip)
		var label: Label = Label.new()
		label.text = "Z%d %s" % [i + 1, tr(zone_name)]
		label.custom_minimum_size = Vector2(150, 0)
		row.add_child(label)
		var range_label: Label = Label.new()
		range_label.add_theme_color_override("font_color", UiTheme.MUTED)
		if i < bounds.size():
			var high_pct: float = bounds[i]
			range_label.text = (
				"%d–%d %s  ·  %d–%d %%"
				% [
					roundi(base * low_pct / 100.0),
					roundi(base * high_pct / 100.0),
					unit,
					roundi(low_pct),
					roundi(high_pct),
				]
			)
			low_pct = high_pct
		else:
			range_label.text = (
				"%d+ %s  ·  %d+ %%" % [roundi(base * low_pct / 100.0), unit, roundi(low_pct)]
			)
		row.add_child(range_label)
		column.add_child(row)
	return column


func _toggle(id: String) -> void:
	_unfolded[id] = not _unfolded.get(id, false)
	if _orqwa != null:
		refresh()


func _set_auto_upload(on: bool, id: String, platform: String) -> void:
	_orqwa.set_auto_upload(id, platform, on)


func _disconnect(id: String, platform: String) -> void:
	if _orqwa.disconnect_account(id, platform):
		refresh()


func _use(id: String) -> void:
	_orqwa.select_profile(id)
	refresh()
	profile_changed.emit()


## Editing a rider makes them the active one: saving does anyway, and the HUD layout edited
## is the active rider's.
func _edit(id: String) -> void:
	if id != _orqwa.profile().get("id", ""):
		_orqwa.select_profile(id)
		refresh()
		profile_changed.emit()
	_dialog.edit(_orqwa.profile(), _orqwa.hud_layout(false), _orqwa.hud_layout(true))


func _ask_delete(id: String, rider_name: String) -> void:
	_deleting = id
	_confirm_delete.dialog_text = tr("“%s” and all their rides are deleted.") % rider_name
	_confirm_delete.popup_centered()


func _delete() -> void:
	var was_active: bool = _deleting == _orqwa.profile().get("id", "")
	if not _orqwa.delete_profile(_deleting):
		return
	_unfolded.erase(_deleting)
	refresh()
	if was_active:
		profile_changed.emit()


func _on_profile_confirmed(
	id: String, profile: Dictionary, ride_hud: PackedStringArray, workout_hud: PackedStringArray
) -> void:
	# Saving makes the rider active, so the layout goes to the right rider.
	if not _orqwa.save_profile(id, profile).is_empty():
		_orqwa.set_hud_layout(ride_hud, false)
		_orqwa.set_hud_layout(workout_hud, true)
	refresh()
	profile_changed.emit()
