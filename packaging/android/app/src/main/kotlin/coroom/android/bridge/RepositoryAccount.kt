package coroom.android.bridge

import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put

suspend fun CoroomRepository.resume(server: String? = null): Account {
    val account = callAs("resume", Account.serializer()) { put("server", server) }
    _account.value = account
    return account
}

suspend fun CoroomRepository.probeServer(url: String, tcpPort: Int? = null): ServerProbe =
    callAs("probe_server", ServerProbe.serializer()) {
        put("url", url)
        put("tcp_port", tcpPort)
    }

suspend fun CoroomRepository.signIn(
    server: String,
    username: String,
    password: String,
    invitation: String? = null,
    displayName: String? = null,
    trustFingerprint: String? = null,
    tcpPort: Int? = null,
): Account {
    val account = callAs("sign_in", Account.serializer()) {
        put("server", server)
        put("username", username)
        put("password", password)
        put("invitation", invitation)
        put("display_name", displayName)
        put("trust_fingerprint", trustFingerprint)
        put("tcp_port", tcpPort)
    }
    _account.value = account
    return account
}

suspend fun CoroomRepository.logout(): String {
    val text = callText("logout") { put("server", _account.value?.server) }
    lobbyMutex.withLock { lobbyServer = null }
    _serverStatus.value = null
    _invitations.value = emptyList()
    _ownRooms.value = emptyList()
    _account.value = null
    return text
}

suspend fun CoroomRepository.friends(): FriendsList =
    callAs("friends", FriendsList.serializer()) { put("server", _account.value?.server) }

suspend fun CoroomRepository.requestFriend(username: String): String = callText("request_friend") { put("username", username) }

suspend fun CoroomRepository.acceptRequest(id: Long): String = callText("accept_request") { put("id", id) }

suspend fun CoroomRepository.declineRequest(id: Long): String = callText("decline_request") { put("id", id) }

suspend fun CoroomRepository.removeFriend(id: Long): String = callText("remove_friend") { put("id", id) }

suspend fun CoroomRepository.avatarPath(user: Long, version: Long): String? {
    val ok = call("avatar") {
        put("user", user)
        put("version", version)
        put("server", _account.value?.server)
    }
    return (ok as? JsonPrimitive)?.contentOrNull
}
