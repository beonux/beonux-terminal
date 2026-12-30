# SPDX-License-Identifier: MIT OR Apache-2.0
# Beonux Terminal starts zsh with this folder as ZDOTDIR. The first thing it does is to put the
# own folder of the person back, so every file of theirs is read as always, in the usual order.

if [[ -n "${BEONUX_ZDOTDIR+set}" ]]; then
  export ZDOTDIR="$BEONUX_ZDOTDIR"
  unset BEONUX_ZDOTDIR
else
  unset ZDOTDIR
fi
if [[ -r "${ZDOTDIR-$HOME}/.zshenv" ]]; then
  source "${ZDOTDIR-$HOME}/.zshenv"
fi

if [[ -o interactive && -z "${_beonux_marks-}" ]]; then
  typeset -g _beonux_marks=1 _beonux_ran=0

  # Every byte that is not plain goes as % and two digits. No other program is started.
  _beonux_encode() {
    emulate -L zsh
    local LC_ALL=C text="$1" sign
    local -i at
    REPLY=""
    for (( at = 1; at <= $#text && at <= 4096; at++ )); do
      sign="$text[at]"
      if [[ "$sign" == [A-Za-z0-9/_.~-] ]]; then
        REPLY+="$sign"
      else
        REPLY+="%${(l:2::0:)$(( [##16] #sign ))}"
      fi
    done
  }

  _beonux_precmd() {
    local -i exit_code=$?
    emulate -L zsh
    local REPLY
    (( _beonux_ran )) && print -rn -- $'\e]133;D;'"$exit_code"$'\a'
    _beonux_ran=0
    _beonux_encode "$PWD"
    print -rn -- $'\e]7;file://'"$HOST$REPLY"$'\a'
    # Some prompts are made anew each time, so this hook stays the last one.
    precmd_functions=("${(@)precmd_functions:#_beonux_precmd}" _beonux_precmd)
    if [[ "$PS1" != *$'\e]133;A'* ]]; then
      PS1=$'%{\e]133;A\a%}'"$PS1"$'%{\e]133;B\a%}'
    fi
  }

  _beonux_preexec() {
    emulate -L zsh
    local REPLY
    _beonux_ran=1
    # A program that is killed leaves the line as it had set it, and every later prompt would be
    # torn. So zsh puts its own back, except after a command that is there to change the line.
    if [[ "$1" == *stty* ]]; then ttyctl -u; else ttyctl -f; fi
    _beonux_encode "$1"
    print -rn -- $'\e]133;C;cmdline_url='"$REPLY"$'\a'
  }

  typeset -ga precmd_functions preexec_functions
  precmd_functions+=(_beonux_precmd)
  preexec_functions+=(_beonux_preexec)
fi
