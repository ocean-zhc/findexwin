import Foundation

@main
enum PolicyChecks {
    static func main() throws {
        let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
        let cases = try JSONSerialization.jsonObject(with: data) as! [[String: Any]]
        for test in cases {
            let name = test["name"] as! String
            let policy = UpdateChannelPolicy(info: test["info"] as! [String: Any])
            let expected = test["configured"] as! Bool
            precondition(policy.isConfigured == expected, "Unexpected runtime policy: \(name)")
            precondition(policy.permitsSession(defaultsSuite: nil, debugUpdates: false) == expected, name)
            precondition(!policy.permitsSession(defaultsSuite: "tests.fork-updates", debugUpdates: false), name)
            precondition(policy.permitsSession(defaultsSuite: "tests.fork-updates", debugUpdates: true) == expected,
                         "Debug flags must not bypass the signed configuration: \(name)")
        }
        print("UpdateChannelPolicy: \(cases.count) runtime cases and session gates passed")
    }
}
