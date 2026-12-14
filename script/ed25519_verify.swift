// Checks a Sparkle EdDSA signature with the app's own SUPublicEDKey,
// independently of Sparkle's tools.
//   swift script/ed25519_verify.swift <public key> <file> <signature>
import CryptoKit
import Foundation

let args = CommandLine.arguments
guard args.count == 4,
      let pub = Data(base64Encoded: args[1]),
      let key = try? Curve25519.Signing.PublicKey(rawRepresentation: pub),
      let signature = Data(base64Encoded: args[3]),
      let data = FileManager.default.contents(atPath: args[2])
else {
    FileHandle.standardError.write(Data("usage: ed25519_verify.swift <public key> <file> <signature>\n".utf8))
    exit(1)
}
guard key.isValidSignature(signature, for: data) else {
    FileHandle.standardError.write(Data("ed25519: the signature of \(args[2]) does not match the app's key\n".utf8))
    exit(1)
}
print("signature ok: \(args[2])")
