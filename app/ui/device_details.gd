class_name DeviceDetails
extends PanelContainer
## The chosen kind of device in full, beside the Devices list (R393): its drawing, its choice
## and search, how it is doing and what there is to set up on it. Where the Devices tab is too
## narrow for both side by side (the ride settings, a small window), the list fills the tab and
## the details open over it in a sheet, closed again to go back to the list.

## Where the details stand beside the list, from this width of the Devices tab on (interface
## units): the list's width and room for a drawing and the choice beside it.
const SIDE_BY_SIDE_FROM: float = 900.0

var _pages: Dictionary[String, Control] = {}
## Each page's title, untranslated: the sheet's, as the highlighted entry names it beside the list.
var _titles: Dictionary[String, String] = {}
var _sheet: AcceptDialog = AcceptDialog.new()
var _shown: String = ""
## Beside the list, or in the sheet.
var _beside: bool = true


func _init() -> void:
	add_theme_stylebox_override("panel", UiTheme.panel())
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	size_flags_vertical = Control.SIZE_EXPAND_FILL
	_sheet.ok_button_text = tr("Done")
	# The pen, the gauge and the phone remote's pen open their own dialogs from the sheet, and
	# only one exclusive child can own a window.
	_sheet.exclusive = false
	# The sheet has its own frame: the pane's panel would be a frame in a frame.
	_sheet.about_to_popup.connect(
		func() -> void: add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	)
	_sheet.visibility_changed.connect(
		func() -> void:
			if not _sheet.visible:
				add_theme_stylebox_override("panel", UiTheme.panel())
	)


## Adds `content` as the page for `role`, titled `title` (translated as it shows) in the sheet;
## hidden until shown.
func add_page(role: String, title: String, content: Control) -> void:
	content.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	content.hide()
	add_child(content)
	_pages[role] = content
	_titles[role] = title


## The page shown, "" before any.
func shown() -> String:
	return _shown


## Shows `role`'s page; in the sheet, `open` opens it too.
func show_page(role: String, open: bool) -> void:
	_shown = role
	for key: String in _pages:
		_pages[key].visible = key == role
	_sheet.title = _titles[role]
	if open and not _beside and not _sheet.visible:
		UiScale.popup(_sheet, Vector2i(640, 560))


## Closes the sheet, should it be open.
func close() -> void:
	_sheet.hide()


## Whether the details are beside the list.
func beside() -> bool:
	return _beside


## Puts the details beside the list, in `place`, when the tab is `width` wide enough for both;
## else into the sheet, which `owner_node` holds (a window takes the theme of the Control it
## hangs from).
func fit(width: float, place: Container, owner_node: Control) -> void:
	var wide: bool = width >= SIDE_BY_SIDE_FROM
	if _sheet.get_parent() == null:
		owner_node.add_child(_sheet)
	if wide == _beside and get_parent() != null:
		return
	_beside = wide
	var into: Node = place if wide else _sheet
	if get_parent() == into:
		return
	if get_parent() == null:
		into.add_child(self)
	else:
		reparent(into, false)
	if wide:
		_sheet.hide()
		add_theme_stylebox_override("panel", UiTheme.panel())


## A device's details: its choice, with `tool` (null for none) and `search` beside it, and how
## it is doing, `state`, under them.
static func controls(
	option: OptionButton, tool: Button, search: Button, state: Label
) -> VBoxContainer:
	# Device names are never translated; the fixed entries are, in code.
	option.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	# Long names are cut rather than widening the details past a small window (R94).
	option.custom_minimum_size = Vector2(200, 0)
	option.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	UiTheme.narrowable(option)
	var row: HBoxContainer = HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.add_child(option)
	if tool != null:
		row.add_child(tool)
	search.custom_minimum_size = Vector2(100, 0)
	row.add_child(search)
	var page: VBoxContainer = VBoxContainer.new()
	page.add_theme_constant_override("separation", 10)
	page.add_child(row)
	state.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	# A reason wraps rather than widening the page (a German one or a Bluetooth stack's runs
	# long).
	state.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	page.add_child(state)
	return page


## Labels the trainer's calibration `button` with whether the trainer is `calibrated`: amber
## Calibrate until it is, green Calibrated after (R374); plain while not `connected`.
static func show_calibrated(button: Button, connected: bool, calibrated: bool) -> void:
	button.text = (
		TranslationServer.translate("Calibrated")
		if calibrated
		else TranslationServer.translate("Calibrate")
	)
	button.icon_alignment = HORIZONTAL_ALIGNMENT_LEFT
	var color: Color = UiTheme.SUCCESS_TEXT if calibrated else UiTheme.WARNING_TEXT
	for part: String in ["font", "icon"]:
		for look: String in ["normal", "hover", "focus", "pressed", "hover_pressed"]:
			var color_name: String = "%s_%s_color" % [part, look]
			if part == "font" and look == "normal":
				color_name = "font_color"
			if connected:
				button.add_theme_color_override(color_name, color)
			else:
				button.remove_theme_color_override(color_name)


## Makes `button` an icon button, `icon` a [UiIcons] name, off until its device connects.
static func tool_button(button: Button, icon: String, tip: String) -> Button:
	button.icon = UiIcons.texture(icon)
	button.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	button.tooltip_text = tip
	button.custom_minimum_size = Vector2(44, 0)
	button.disabled = true
	return button
