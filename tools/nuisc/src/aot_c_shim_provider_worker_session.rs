// Opt-in serial adapter transport. The registered executable owns its resources;
// the worker owns the process, each request's descriptors and output validation.
pub(crate) fn append_session_helpers(out: &mut String) {
    out.push_str(
        r#"
static int nuis_adapter_session_fd = -1;
static pid_t nuis_adapter_session_pid = -1;
static char nuis_adapter_session_hash[19];
static char nuis_adapter_session_path[2048];

static int nuis_adapter_session_close(void) {
    if (nuis_adapter_session_fd < 0) return 1;
    close(nuis_adapter_session_fd);
    nuis_adapter_session_fd = -1;
    int status = 0;
    pid_t result;
    do {
        result = waitpid(nuis_adapter_session_pid, &status, 0);
    } while (result < 0 && errno == EINTR);
    return result == nuis_adapter_session_pid && WIFEXITED(status) && !WEXITSTATUS(status);
}

static int nuis_adapter_session_open(const char* executable, const char* hash, int protocol) {
    if (nuis_adapter_session_fd >= 0) {
        if (strcmp(hash, nuis_adapter_session_hash) == 0
            && strcmp(executable, nuis_adapter_session_path) == 0) return 1;
        if (!nuis_adapter_session_close()) return 0;
    }
    int pair[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, pair) != 0) return 0;
    int flags = fcntl(pair[0], F_GETFD);
    int valid = flags >= 0 && fcntl(pair[0], F_SETFD, flags | FD_CLOEXEC) == 0;
#ifdef SO_NOSIGPIPE
    int enabled = 1;
    valid = valid && setsockopt(pair[0], SOL_SOCKET, SO_NOSIGPIPE, &enabled, sizeof(enabled)) == 0;
#endif
    pid_t child = valid ? fork() : -1;
    if (child == 0) {
        // In particular, do not keep the first request's carriers open for
        // the lifetime of the adapter. Every dispatch uses SCM_RIGHTS.
        close(pair[0]);
        close(protocol);
        close(nuis_provider_worker_socket);
        for (size_t i = 0; i < nuis_provider_worker_fd_count; ++i)
            close(nuis_provider_worker_fds[i]);
        close(fileno(nuis_provider_worker_output_files[0]));
        if (pair[1] != STDIN_FILENO) {
            if (dup2(pair[1], STDIN_FILENO) < 0) _exit(126);
            close(pair[1]);
        }
        execl(executable, executable, "--nuis-fd-session-v1", (char*)NULL);
        _exit(127);
    }
    close(pair[1]);
    if (child < 0) {
        close(pair[0]);
        return 0;
    }
    nuis_adapter_session_pid = child;
    nuis_adapter_session_fd = pair[0];
    memcpy(nuis_adapter_session_hash, hash, sizeof(nuis_adapter_session_hash));
    snprintf(nuis_adapter_session_path, sizeof(nuis_adapter_session_path), "%s", executable);
    return 1;
}

// One outstanding request per worker. The private receipt file carries the
// bounded launch text on entry; the adapter replaces it with the reply before
// acknowledging. No file descriptor numbers cross the process boundary.
static int nuis_adapter_session_dispatch(
    const char* executable, const char* hash, FILE* protocol_file,
    size_t output_length, size_t count, char** args) {
    int protocol = fileno(protocol_file);
    if (nuis_provider_worker_output_count != 1
        || nuis_provider_worker_input_fd_count > NUIS_PROVIDER_WORKER_MAX_FDS)
        return 0;
    char request[NUIS_PROVIDER_WORKER_MAX_FRAME_BYTES];
    int header = snprintf(request, sizeof(request), "%zu:%zu:48\n",
        nuis_provider_worker_adapter_payload_offsets[0], output_length);
    if (header <= 0 || (size_t)header >= sizeof(request)) return 0;
    size_t used = (size_t)header;
    for (size_t i = 0; i < count; ++i) {
        const char* arg = args[i];
        if (strncmp(arg, "literal:", 8) && strncmp(arg, "descriptor-path:", 16)
            && strncmp(arg, "descriptor-carrier:", 19)) return 0;
        size_t length = strlen(arg);
        if (length >= 2048 || length >= sizeof(request) - used || strchr(arg, '\n')) return 0;
        memcpy(request + used, arg, length);
        used += length;
        request[used++] = '\n';
    }
    if (pwrite(protocol, request, used, 0) != (ssize_t)used
        || !nuis_adapter_session_open(executable, hash, protocol)) return 0;

    int fds[2 + NUIS_PROVIDER_WORKER_MAX_FDS];
    fds[0] = protocol;
    fds[1] = fileno(nuis_provider_worker_output_files[0]);
    memcpy(fds + 2, nuis_provider_worker_fds, nuis_provider_worker_input_fd_count * sizeof(int));
    unsigned char number = (unsigned char)(2 + nuis_provider_worker_input_fd_count);
    size_t bytes = number * sizeof(int);
    union { struct cmsghdr align; char raw[CMSG_SPACE(sizeof(fds))]; } control = {0};
    struct iovec io = { .iov_base = &number, .iov_len = 1 };
    struct msghdr message = {0};
    message.msg_iov = &io;
    message.msg_iovlen = 1;
    message.msg_control = control.raw;
    message.msg_controllen = CMSG_SPACE(bytes);
    struct cmsghdr* rights = CMSG_FIRSTHDR(&message);
    rights->cmsg_level = SOL_SOCKET;
    rights->cmsg_type = SCM_RIGHTS;
    rights->cmsg_len = CMSG_LEN(bytes);
    memcpy(CMSG_DATA(rights), fds, bytes);
    int flags = 0;
#ifdef MSG_NOSIGNAL
    flags = MSG_NOSIGNAL;
#endif
    // A lost acknowledgement is terminal. Never replay an uncertain dispatch.
    if (sendmsg(nuis_adapter_session_fd, &message, flags) != 1) return 0;
    unsigned char status = 1;
    ssize_t received;
    do {
        received = recv(nuis_adapter_session_fd, &status, 1, 0);
    } while (received < 0 && errno == EINTR);
    // Only an explicit reply permits the worker to read this file. On EOF
    // it might still contain launch arguments rather than diagnostics.
    if (received != 1 || status > 1) return 0;
    return status == 0 ? 1 : -1;
}
"#,
    );
}
