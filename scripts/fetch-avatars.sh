#!/usr/bin/env bash
# Puts the browsers' own profile drawings in brand/avatars: Mozilla's 28 profile
# avatars at 20 and 48 pixels with the MPL 2.0 text, and Chromium's person-in-a-circle
# mark and its logo with their licence.
# Each file is pinned to one commit of its source repository, the MPL text to the
# copy Mozilla publishes, and checked against its SHA-256 before it is kept. A file already there with the right
# checksum is left alone, so the script is safe to run again.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

firefox_commit="39b73ebee0a552109b16072838a7c46f45f8e3b7"
firefox_base="https://raw.githubusercontent.com/mozilla-firefox/firefox/$firefox_commit/browser/components/profiles/content/assets"

mpl_url="https://www.mozilla.org/media/MPL/2.0/index.txt"
mpl_checksum="3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04"

chromium_commit="88de521f64061d9e91709145bfeaab4af923fb2c"
chromium_base="https://chromium.googlesource.com/chromium/src/+/$chromium_commit"

firefox_files=(
  "20_barbell.svg|af37365acbbe66d56a55b0d45b8b86dc4296b7b304f7b9cbde20db938bf50152"
  "48_barbell.svg|67982b92cc741d11a3003b9e6703bf13feca3264063cde888b59dce244a47248"
  "20_bike.svg|1872440cbde7af2320174ca7714882474004267f2d80409c924887c1c3938aba"
  "48_bike.svg|327c21aacf41bc3110be77e20c30122a05e4631fb669086d9ae9a9fc1cea0f5c"
  "20_book.svg|d9962109c9f9b6254daec42187b020d79990e9139ceaa45f74fa3a2a08c27e14"
  "48_book.svg|4458e8619b40411712b44f5d890c5e70b4e001cf4b9cd4853f83534fbc1a0b17"
  "20_briefcase.svg|9b21f472dd5bd41763d1f5232825e7c9d5612c90cc6fb263b7ed863c8126e461"
  "48_briefcase.svg|5c1af7ce57d005fab452f70d6e237ab6317828fe70f0768bf3ba8ed4d35449d0"
  "20_canvas.svg|6d4a7ffa29f3a97228b6f2cec00c7f79220a41110c7c1fd75511aedd8f98c511"
  "48_canvas.svg|2a3a9216512f5544b736323759e56ff991226987efccbe189548d593e9eedb3f"
  "20_craft.svg|c8abd2d05d003317bb0dfc197fda078f4f737c15609c54a511ded4d529cc64e6"
  "48_craft.svg|56eb49c151648331ed616d52de7c176d844501ddaa31a81b966961797d66fdfc"
  "20_default-favicon.svg|7b7434e287aefde158ff7df9e41feff3af79bc53f0b67b67e43cf24ead024ddc"
  "48_default-favicon.svg|fb6117bdb8a8684604d8c72148482909bb9ac284950acba8d2698e00f15b1e5b"
  "20_diamond.svg|23ca42c5ca4ab9b16110db22b29e0f12b85aa3086e94066e952d77979c1fbbdb"
  "48_diamond.svg|5f82eeca057a1660f9ef674a4ceb8a39ad7e6302995b17def8962766c3a19104"
  "20_flower.svg|232c2034b67712c750f3da1bb5d902c44b6cc2e648f4ce010798b95385a8cf93"
  "48_flower.svg|56c8b6bd5b8e7c2fdd902ce48fe60502a26701d48942a656aea88baf60879e07"
  "20_folder.svg|98d36e3eedff55ae57dd32d46389c34a9e963282ee9e4b6fd318f4129dbc1393"
  "48_folder.svg|4e290eaa44d9ec3a601c5803e9d71ff4c447dd0d800c5bc1438102b475bff1a7"
  "20_hammer.svg|d93c2b96800155ab4fe08b55c989e8faa6c7bbdf4f8c0461bdabdca41bbdae40"
  "48_hammer.svg|350c51ecb8acb6249f2e9a47e7dd4d63c777fc5c4a0f408515b0337ea57424e1"
  "20_heart.svg|bb82bc17781733db663ace79b4725da562c28c262e1e832781081d7d6a565a7d"
  "48_heart.svg|1be4849db9e87b30e9a6c4ee47525a90b8d31eabe1890151576664b996dc71af"
  "20_heart-rate.svg|00c668cf65ec532f8107c0295a944d2a37479221ad07a122f154840dd55ef7ec"
  "48_heart-rate.svg|9680933ed0015cfb9ce9e775a69cfbf45c383313921f6ec4f6aa327eaff84ece"
  "20_history.svg|f2a33218da4e319e17b7bc529dfe271977b7385f61e02b9b0199f5ea78d7dded"
  "48_history.svg|913edf744040497cd8e0c38f85c32b2acd257d3f287a235cc2a5bf5f0f630db1"
  "20_leaf.svg|0afcd43d77016afe40d9314d8675157f6af3e5369b3d4326051b9fa4f4edea59"
  "48_leaf.svg|83563afc2df7c7d482cce0bec53ead5d5a76b0513f16c021f6f6060c664b5933"
  "20_lightbulb.svg|71d0e249f81ae3a7137b75299c38026525111817ae11497e2a749957494d9c84"
  "48_lightbulb.svg|d478fef4336332c6aeff35331ad2498590a45f6924b4f1c5cfd10b486439e871"
  "20_makeup.svg|707392c0b77c60f8fa806d5c6a00e71e254429bc2fa7ce38f69584992ceadea7"
  "48_makeup.svg|c6638abaa366a15f82851bddbd91fee85e0eb3976e80b7972cf1ed03900c39b5"
  "20_message.svg|06f30e9ea4303e89d546560eba3dabc359701a91e709566b53ffa0202cde3372"
  "48_message.svg|507bd9d2528afcd89801f5454105566f4f46d0dfb9b6ead33a64dd63657293f8"
  "20_musical-note.svg|ab64c99c6f85b99d5789a9924a0b310720f1b94c42c8f31fdb2c757207d5cb0d"
  "48_musical-note.svg|67f7b5c9a22b764f5eccbb2e1cc745ad62878d656c1f2e785a3d88808553d5ce"
  "20_palette.svg|2338144432c0cf87aff05288abf3aa8b461d9b14213e3d8848f70784f8cd0ef3"
  "48_palette.svg|890bb87eec9d3e463b380d5d54e6d68b87190ee0391e51f52ee64a9a58d67980"
  "20_paw-print.svg|9ee5aba56f7000a401383997cca527b588635043f976eb6d2898c8fabc84c262"
  "48_paw-print.svg|d84c0c12c15de9dc344ff8e05b5edf282ccd486622d10edaf42a3bcd60106ed6"
  "20_plane.svg|d51711bcdcd7f1df819de5f5dd6514cff32c41065e7d36916f9fd3526862a2d0"
  "48_plane.svg|18fe2e814975ccb12d55ff10b0afd06301ef4f205d090e9241f087c3ada3454a"
  "20_present.svg|cac4af9f54cd5d130be2de44bb2037251c069a71d49cafe79e91d2b3cf508148"
  "48_present.svg|baae9935f4ca75e88ee1610fba066bdba564f3f5740ae601b12714b8dee9d106"
  "20_shopping.svg|a52d1dd9f8054aca6206f66945e1ad518886a99b3914b983543f6648b3bc25b3"
  "48_shopping.svg|97ad83f045d0faf7fe268d26840742875e4957ef5596a942a0ceaf8c70732beb"
  "20_soccer.svg|b915756de62cc001e4f0eb2eb04849ce2033a50e1ad07fb5f598b35a4fe65c61"
  "48_soccer.svg|b32cd4591c5a9ceab207ad12bae82174f9bec8512f09c1690cc33c4d93b959be"
  "20_sparkle-single.svg|49333a304af774ff85adbead213da797fc6b1192e5f69c931d810519c7766f0e"
  "48_sparkle-single.svg|c63148bc4da6d0389af9694a42ab4232019e2eed4dfa1e8486aa1c19d13cfafe"
  "20_star.svg|eec3891a392c39c3b3723feb261fd4677e683d2da14433b958e61913c9606f09"
  "48_star.svg|821f040745d2cddb8126a555d1d749426fe5dcc4756f54c8713f6eccd23cea47"
  "20_video-game-controller.svg|c59fe654317ad8386f5ca8af10f991ba4058a32b5f583c88d68978000a04984a"
  "48_video-game-controller.svg|ca570357b6653d2eee71a193c0e000f2409b2bac8ad6b4218239ac201fd97b5e"
)

chromium_files=(
  "account_circle.icon|chrome/app/vector_icons/account_circle.icon|38bc7c9bd3df921cc987c2bca2b759d5fbd4928087ef6b3ec89b716d1aa59948"
  "product_logo.svg|chrome/app/theme/chromium/product_logo.svg|8d258980e03725a15d842cce436f566ec9de945f9c306b547325458ac1efd900"
  "LICENSE|LICENSE|368cca1106be99d39ecd32a38d8305585d802a475effb66380b91ffc9bcf709b"
)

checksum() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

keep() {
  local name="$1" target="$2" expected="$3"
  local actual
  actual="$(checksum "$work/$name")"
  if [[ "$actual" != "$expected" ]]; then
    echo "refused  $name: its checksum is $actual, and $expected was expected" >&2
    exit 1
  fi
  mv "$work/$name" "$target"
  echo "fetched  $name"
}

present() {
  [[ -f "$1" && "$(checksum "$1")" == "$2" ]]
}

dest="$root/brand/avatars/firefox"
mkdir -p "$dest"
for entry in "${firefox_files[@]}"; do
  IFS='|' read -r name expected <<<"$entry"
  if present "$dest/$name" "$expected"; then
    echo "ok       $name"
    continue
  fi
  curl --fail --silent --show-error --location --output "$work/$name" "$firefox_base/$name"
  keep "$name" "$dest/$name" "$expected"
done

if present "$dest/LICENSE" "$mpl_checksum"; then
  echo "ok       LICENSE"
else
  curl --fail --silent --show-error --location --output "$work/LICENSE" "$mpl_url"
  keep "LICENSE" "$dest/LICENSE" "$mpl_checksum"
fi

dest="$root/brand/avatars/chromium"
mkdir -p "$dest"
for entry in "${chromium_files[@]}"; do
  IFS='|' read -r name source expected <<<"$entry"
  if present "$dest/$name" "$expected"; then
    echo "ok       $name"
    continue
  fi
  curl --fail --silent --show-error --location "$chromium_base/$source?format=TEXT" | base64 --decode >"$work/$name"
  keep "$name" "$dest/$name" "$expected"
done

echo "The drawings are in $root/brand/avatars"
