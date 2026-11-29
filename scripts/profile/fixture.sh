#!/usr/bin/env bash
# usage: fixture.sh <folder> <profiles> <blauncher>
# Makes a made-up machine in <folder> for one profiling pass: a home of its own with Google Chrome,
# Firefox and Zen data folders holding <profiles> invented profiles between them, desktop entries
# whose programs are stand-ins that only log how they were started, and the launcher's database
# seeded through blauncher with folders, pins, a name of its own and one site rule.
# Every name, address and picture is invented here; nothing is read from a real browser.
set -euo pipefail

dir="$1"
count="$2"
blauncher="$3"

home="$dir/home"
share="$dir/share"
bin="$dir/bin"
icons="$dir/icons"
rm -rf "$dir"
mkdir -p "$home/.config/google-chrome" "$home/.mozilla/firefox" "$home/.zen" "$home/.local/share" \
  "$share/applications" "$bin" "$icons" "$dir/hand/data" "$dir/hand/moved"

adjectives=(Amber Brisk Cobalt Dusky Ember Fallow Gilded Hollow Ivory Jasper Kindled Lunar Mossy Nimble Opal Pewter
  Quiet Russet Silver Tawny Umber Velvet Willow Xenial Yonder Zephyr Łąkowy Öländsk Søndre Žlutý Ветреный Ήπιος)
nouns=(Atlas Beacon Cedar Delta Estuary Foundry Garnet Harbor Inlet Juniper Kestrel Lantern Meadow Nectar Orchard
  Pinnacle Quarry Ridge Station Thicket Upland Vantage Wharf Yardarm Zenith Staging Standup Instant Studio Stanza Mustang Vista)
firsts=(ines tomas arvid noor kaito lena dario wren sefa milo yara oskar)
lasts=(okafor brandt sato haugen ferreira lindqvist mbeki rossi novak quill)
domains=(lanternworks.example tessel.example harborco.example quarrylane.example fieldnotes.example)

name_of() {
  local i="$1"
  local width=${#adjectives[@]}
  local a=${adjectives[i % width]}
  local n=${nouns[(i / width + 5 * (i % width)) % ${#nouns[@]}]}
  local round=$((i / (width * ${#nouns[@]})))
  local name="$a $n"
  ((round > 0)) && name="$name $((round + 1))"
  ((i % 11 == 5)) && name="Client: $name and the long-running quarterly planning group"
  printf '%s' "$name"
}

account_of() {
  local i="$1"
  ((i % 3 == 0)) || return 0
  printf '%s.%s%d@%s' "${firsts[i % ${#firsts[@]}]}" "${lasts[i % ${#lasts[@]}]}" "$i" "${domains[i % ${#domains[@]}]}"
}

magick -size 128x128 xc:none -fill '#2f6db5' -draw 'circle 64,64 64,4' -fill '#f4c542' -draw 'circle 64,64 64,40' "$icons/chrome.png"
magick -size 128x128 xc:none -fill '#e8642c' -draw 'circle 64,64 64,4' -fill '#5b2a86' -draw 'circle 64,64 64,36' "$icons/firefox.png"
magick -size 128x128 xc:none -fill '#1d1d1f' -draw 'roundrectangle 8,8 120,120 24,24' -fill '#f2f2f2' -draw 'circle 64,64 64,30' "$icons/zen.png"
pictures=()
colours=('#3a6ea5' '#c2563a' '#4f8a3b' '#8a3b7d' '#b8902a' '#2a8a86')
for p in "${!colours[@]}"; do
  magick -size 256x256 "gradient:${colours[p]}-#f6efe3" -fill '#ffffff' -draw "circle 128,104 128,$((60 + p * 4))" \
    -draw 'ellipse 128,236 84,70 180,360' "$icons/picture-$p.png"
  pictures+=("$icons/picture-$p.png")
done

for b in chrome firefox zen; do
  cat >"$bin/$b-standin" <<EOF
#!/bin/sh
t=\$(/usr/bin/date +%s%6N)
{ printf '%s $b' "\$t"; for a in "\$@"; do printf ' [%s]' "\$a"; done; printf '\n'; } >>"$dir/launches.log"
EOF
  chmod +x "$bin/$b-standin"
done
cp "$bin/zen-standin" "$dir/hand/Thornbury"
sed -i 's/ zen/ thornbury/' "$dir/hand/Thornbury"
cp "$bin/zen-standin" "$dir/hand/Wrenfold"
sed -i 's/ zen/ wrenfold/' "$dir/hand/Wrenfold"

entry() {
  cat >"$share/applications/$1" <<EOF
[Desktop Entry]
Type=Application
Name=$2
Exec=$bin/$3 %U
Icon=$icons/$4.png
Categories=Network;WebBrowser;
MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;
EOF
}
entry google-chrome.desktop "Google Chrome" chrome-standin chrome
entry firefox.desktop Firefox firefox-standin firefox
entry zen.desktop Zen zen-standin zen

chrome_count=$((count / 2))
firefox_count=$((count * 3 / 10))
zen_count=$((count - chrome_count - firefox_count))

chrome_dir="$home/.config/google-chrome"
{
  printf '{"profile":{"last_used":"Profile 2","info_cache":{'
  for ((i = 0; i < chrome_count; i++)); do
    key="Profile $((i + 1))"
    ((i == 0)) && key="Default"
    mkdir -p "$chrome_dir/$key"
    ((i > 0)) && printf ','
    printf '"%s":{"name":"%s","active_time":%d.5,"avatar_icon":"chrome://theme/IDR_PROFILE_AVATAR_%d"' \
      "$key" "$(name_of "$i")" $((1764000000 + i * 3607)) $((i % 56))
    printf ',"default_avatar_fill_color":%d,"default_avatar_stroke_color":%d' \
      $((-16777216 + (i * 2654435) % 16777216)) $((-16777216 + (i * 40503) % 16777216))
    account="$(account_of "$i")"
    [[ -n "$account" ]] && printf ',"user_name":"%s","gaia_name":"%s"' "$account" "$(name_of $((i + 7)))"
    if ((i % 4 == 1)); then
      cp "${pictures[i % ${#pictures[@]}]}" "$chrome_dir/$key/Google Profile Picture.png"
      printf ',"gaia_picture_file_name":"Google Profile Picture.png","use_gaia_picture":true,"is_using_default_avatar":false'
    else
      printf ',"is_using_default_avatar":%s' "$([[ $((i % 2)) == 0 ]] && echo true || echo false)"
    fi
    ((i % 9 == 4)) && printf ',"is_managed":1,"hosted_domain":"%s"' "${domains[i % ${#domains[@]}]}"
    printf '}'
  done
  printf '}}}\n'
} >"$chrome_dir/Local State"

firefox_family() {
  local data="$1" amount="$2" offset="$3"
  {
    for ((i = 0; i < amount; i++)); do
      local n=$((offset + i))
      local folder
      folder="$(printf '%08x.%s' $((n * 2654435761 % 4294967296)) "p$n")"
      mkdir -p "$data/$folder"
      local account
      account="$(account_of "$n")"
      if [[ -n "$account" ]]; then
        printf '{"version":1,"accountData":{"uid":"%032x","email":"%s"}}\n' "$n" "$account" >"$data/$folder/signedInUser.json"
      fi
      printf '[Profile%d]\nName=%s\nIsRelative=1\nPath=%s\n' "$i" "$(name_of "$n")" "$folder"
      ((i == 0)) && printf 'Default=1\n'
      printf '\n'
    done
    printf '[General]\nStartWithLastProfile=1\nVersion=2\n'
  } >"$data/profiles.ini"
}
firefox_family "$home/.mozilla/firefox" "$firefox_count" "$chrome_count"
firefox_family "$home/.zen" "$zen_count" $((chrome_count + firefox_count))

for hand in data moved; do
  mkdir -p "$dir/hand/$hand/0000.kept"
  printf '[Profile0]\nName=Kept by hand\nIsRelative=1\nPath=0000.kept\nDefault=1\n\n[General]\nStartWithLastProfile=1\nVersion=2\n' \
    >"$dir/hand/$hand/profiles.ini"
done

cat >"$dir/env.sh" <<EOF
launcher_env=(env -i HOME="$home" XDG_DATA_HOME="$home/.local/share" XDG_CONFIG_HOME="$home/.config"
  XDG_DATA_DIRS="$share" PATH="$bin:/usr/local/bin:/usr/bin:/bin" LANG=C.UTF-8)
EOF
# shellcheck source=/dev/null
. "$dir/env.sh"
cli() { "${launcher_env[@]}" "$blauncher" "$@" >/dev/null; }

cli settings --set theme=light close-after-open=on
cli folder add --name Clients --icon briefcase
cli folder add --name Research --icon flask
cli folder add --name Home --icon house
for ((i = 2; i < chrome_count; i += 25)); do cli profile edit "chrome/Profile $((i + 1))" --folder Clients; done
for ((i = 3; i < firefox_count; i += 40)); do
  cli profile edit "firefox/$(printf '%08x.%s' $(((chrome_count + i) * 2654435761 % 4294967296)) "p$((chrome_count + i))")" --folder Research
done
for i in 3 5 7; do ((i < chrome_count)) && cli profile edit "chrome/Profile $((i + 1))" --pin; done
cli profile edit "firefox/$(printf '%08x.%s' $((chrome_count * 2654435761 % 4294967296)) "p$chrome_count")" --pin --folder Home
cli profile edit "chrome/Profile 2" --name "Desk copy"
cli rule set ruled.example --profile "chrome/Profile 2"
printf '%s\n' "$chrome_count chrome, $firefox_count firefox, $zen_count zen" >"$dir/counts.txt"
