@echo off
REM Se placer dans le dossier ou se trouve ce fichier batch
cd /d "%~dp0"

REM Activer l'environnement virtuel (le mot-cle "call" est obligatoire en batch)
call .\venv\Scripts\activate.bat

REM Installer les dépendances
REM .\python-embed\python.exe -m pip install -r requirements.txt

REM Executer le script Python
.\python-embed\python.exe motion_beep.py