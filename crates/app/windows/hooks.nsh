; This Source Code Form is subject to the terms of the Mozilla Public
; License, v. 2.0. If a copy of the MPL was not distributed with this
; file, You can obtain one at https://mozilla.org/MPL/2.0/.

; Connects every AI app found on the computer the first time, so that nothing is left to do by hand (a
; later installation leaves alone what the user disconnected), and takes the connections out again before the program is removed. The archive stays.

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Connecting Antimatter to the AI apps on this computer"
  nsExec::ExecToLog '"$INSTDIR\antimatter.exe" setup'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::ExecToLog '"$INSTDIR\antimatter.exe" setup --remove'
    Pop $0
  ${EndIf}
!macroend
