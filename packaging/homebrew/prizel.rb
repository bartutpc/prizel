cask "prizel" do
  version "1.3.1"
  sha256 "d0c56265f77ad0ccbc8c900802f2041f9c3136ddfabec5667da66740ecc3342e"
  url "https://github.com/bartutpc/prizel/releases/download/v#{version}/Prizel_#{version}_universal.dmg"
  name "Prizel"
  desc "Offline-first native desktop and CLI file converter (56 formats) and local PDF toolkit"
  homepage "https://bartutpc.github.io/prizel/"

  livecheck do
    url :url
    strategy :github_latest
  end

  app "Prizel.app"

  zap trash: [
    "~/Library/Application Support/com.prizel.app",
    "~/Library/Caches/com.prizel.app",
    "~/Library/Preferences/com.prizel.app.plist",
  ]

  caveats <<~EOS
    Prizel is currently unsigned on macOS (no Apple Developer notarization certificate yet).
    If macOS Gatekeeper blocks the first launch, run:
      xattr -cr "/Applications/Prizel.app"
  EOS
end
