import Foundation
let args = CommandLine.arguments
guard args.count == 3 else { fatalError("replay rom.nes input.csv") }
print(try replay(Data(contentsOf: URL(fileURLWithPath: args[1])),
                 String(contentsOfFile: args[2], encoding: .utf8)), terminator: "")
