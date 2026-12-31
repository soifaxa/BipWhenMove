Set fso = CreateObject("Scripting.FileSystemObject")
Set sh = CreateObject("WScript.Shell")

folder = fso.GetParentFolderName(WScript.ScriptFullName)
sh.CurrentDirectory = folder

pythonw = folder & "\.venv\Scripts\pythonw.exe"
If Not fso.FileExists(pythonw) Then
  pythonw = folder & "\venv\Scripts\pythonw.exe"
End If

If Not fso.FileExists(pythonw) Then
  MsgBox "Virtual environment not found. Run the install steps in README.md first.", vbCritical, "BipWhenMove"
  WScript.Quit 1
End If

sh.Run """" & pythonw & """ """ & folder & "\motion_beep.py""", 0, False
