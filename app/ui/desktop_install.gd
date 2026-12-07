class_name DesktopInstall
extends Node
## Installing Velorbit into the desktop and uninstalling it (R343). The core does the work;
## this asks the rider. On Linux, Velorbit started from its downloaded AppImage offers to
## install itself, then starts again from the installed copy. Uninstalling, from Settings →
## About, asks whether the rider's rides, courses and settings go too.

var _offer: ConfirmationDialog = ConfirmationDialog.new()
var _uninstall: ConfirmationDialog = ConfirmationDialog.new()
var _remove_data: CheckBox = CheckBox.new()
var _problem: AcceptDialog = AcceptDialog.new()


## Runs `--install` or `--uninstall [--remove-data]` given after `--` on the command line (the
## one-line installer and the AppRun pass them so), printing the answer as JSON. Whether there
## was one: the caller then quits.
static func run_command_line() -> bool:
	var args: PackedStringArray = OS.get_cmdline_user_args()
	# The JSON line is for the one-line installer; the sentence after it for the rider.
	if args.has("--install"):
		var answer: Dictionary = OrqwaCore.install_into_desktop()
		print(JSON.stringify(answer))
		if answer["ok"]:
			print("Velorbit is installed: open it from your applications menu.")
		else:
			printerr("Velorbit could not install itself: %s" % answer["error"])
		return true
	if args.has("--uninstall"):
		var remove_data: bool = args.has("--remove-data")
		var error: String = OrqwaCore.uninstall(remove_data, OS.get_user_data_dir())
		print(JSON.stringify({"ok": error.is_empty(), "error": error}))
		if not error.is_empty():
			printerr("Velorbit could not be uninstalled: %s" % error)
		elif remove_data:
			print("Velorbit is uninstalled, with your rides, courses and settings.")
		else:
			print("Velorbit is uninstalled. Your rides, courses and settings are kept.")
		return true
	return false


## Whether this Velorbit was installed, and so can be uninstalled from Settings → About.
static func can_uninstall() -> bool:
	return OrqwaCore.desktop_state() == "installed"


func _init() -> void:
	for dialog: AcceptDialog in [_offer, _uninstall, _problem]:
		dialog.theme = UiTheme.build()
		dialog.exclusive = true
		add_child(dialog)
	_offer.confirmed.connect(_install)
	_uninstall.confirmed.connect(_on_uninstall_confirmed)
	var body: VBoxContainer = VBoxContainer.new()
	body.add_theme_constant_override("separation", 12)
	var text: Label = Label.new()
	text.name = "Text"
	text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	text.custom_minimum_size = Vector2(420, 0)
	body.add_child(text)
	body.add_child(_remove_data)
	_uninstall.add_child(body)
	_translate()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_translate()


func _translate() -> void:
	_offer.title = tr("Install Velorbit")
	_offer.dialog_text = (
		tr("Install Velorbit on this computer?")
		+ "\n\n"
		+ tr("It is added to your applications menu and dock, and keeps itself up to date.")
	)
	_offer.ok_button_text = tr("Install")
	_offer.cancel_button_text = tr("Not now")
	_uninstall.title = tr("Uninstall Velorbit")
	var text: Label = _uninstall.find_child("Text", true, false)
	text.text = tr("Velorbit is removed from this computer and quits.")
	_remove_data.text = tr("Also delete my rides, courses and settings")
	_uninstall.ok_button_text = tr("Uninstall")
	_uninstall.cancel_button_text = tr("Cancel")
	_problem.title = tr("Velorbit")


## Offers to install Velorbit when it runs from its downloaded AppImage.
func offer_if_installable() -> void:
	if OrqwaCore.desktop_state() == "installable":
		_offer.popup_centered()


## Asks before uninstalling, the rider's data kept unless they tick otherwise.
func ask_uninstall() -> void:
	_remove_data.button_pressed = false
	_uninstall.popup_centered()


## Installs, then starts the installed Velorbit and quits this one, so updates and the menu
## entry use the same copy.
func _install() -> void:
	var answer: Dictionary = OrqwaCore.install_into_desktop()
	if not answer["ok"]:
		_tell(tr("Velorbit could not install itself: %s") % answer["error"])
		return
	var installed: String = answer["path"]
	OS.create_process(installed, PackedStringArray())
	get_tree().quit()


func _on_uninstall_confirmed() -> void:
	var error: String = OrqwaCore.uninstall(_remove_data.button_pressed, OS.get_user_data_dir())
	if not error.is_empty():
		_tell(tr("Velorbit could not be uninstalled: %s") % error)
		return
	get_tree().quit()


func _tell(text: String) -> void:
	_problem.dialog_text = text
	_problem.popup_centered()
