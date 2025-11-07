const std = @import("std");
const eth = @import("ethereum.zig");
const hex = @import("hex.zig");

const Allocator = std.mem.Allocator;

const default_server_url = "http://127.0.0.1:5004";

pub const Status = enum { accept, reject };

pub const Client = struct {
    allocator: Allocator,
    server_url: []u8,
    http_client: std.http.Client,

    pub fn init(allocator: Allocator) !Client {
        const http_client = std.http.Client{ .allocator = allocator };
        return .{
            .allocator = allocator,
            .server_url = try determineServerUrl(allocator),
            .http_client = http_client,
        };
    }

    pub fn deinit(self: *Client) void {
        self.http_client.deinit();
        self.allocator.free(self.server_url);
    }

    pub fn finish(self: *Client, status: Status) !FinishOutcome {
        const body = FinishPayload{ .status = statusString(status) };
        const payload = try std.json.Stringify.valueAlloc(self.allocator, body, .{});
        defer self.allocator.free(payload);

        var response = try self.postJson("finish", payload);
        defer response.deinit(self.allocator);

        return switch (response.status) {
            .accepted => .no_request,
            .ok => try self.parseFinishResponse(response.body),
            else => error.UnexpectedStatus,
        };
    }

    pub fn notice(self: *Client, payload: []const u8) !void {
        try self.sendPayloadRequest("notice", payload);
    }

    pub fn report(self: *Client, payload: []const u8) !void {
        try self.sendPayloadRequest("report", payload);
    }

    pub fn exception(self: *Client, payload: []const u8) !void {
        try self.sendPayloadRequest("exception", payload);
    }

    pub fn voucher(self: *Client, destination: eth.Address, payload: []const u8) !void {
        const destination_hex = try hex.encodePrefixedLower(self.allocator, destination[0..]);
        defer self.allocator.free(destination_hex);

        const payload_hex = try hex.encodePrefixedLower(self.allocator, payload);
        defer self.allocator.free(payload_hex);

        const request = VoucherEnvelope{
            .destination = destination_hex,
            .payload = payload_hex,
        };
        try self.sendJson("voucher", request);
    }

    fn parseFinishResponse(self: *Client, body: []const u8) !FinishOutcome {
        var parsed = try std.json.parseFromSlice(FinishEnvelope, self.allocator, body, .{});
        defer parsed.deinit();

        const kind = std.meta.stringToEnum(RequestType, parsed.value.request_type) orelse
            return error.UnknownRequestType;

        return switch (kind) {
            .advance_state => blk: {
                const request = try parseAdvanceRequest(self.allocator, parsed.value.data);
                break :blk .{ .advance_state = request };
            },
            .inspect_state => blk: {
                const request = try parseInspectRequest(self.allocator, parsed.value.data);
                break :blk .{ .inspect_state = request };
            },
        };
    }

    fn postJson(self: *Client, endpoint: []const u8, body: []const u8) !HttpResponse {
        const url = try self.buildUrl(endpoint);
        defer self.allocator.free(url);

        const headers = [_]std.http.Header{
            .{ .name = "content-type", .value = "application/json" },
        };

        var response_writer = std.io.Writer.Allocating.init(self.allocator);
        defer response_writer.deinit();

        const result = try self.http_client.fetch(.{
            .location = .{ .url = url },
            .method = .POST,
            .payload = body,
            .extra_headers = &headers,
            .response_writer = &response_writer.writer,
            .redirect_behavior = .not_allowed,
        });

        return .{
            .status = result.status,
            .body = try response_writer.toOwnedSlice(),
        };
    }

    fn buildUrl(self: *Client, endpoint_raw: []const u8) ![]u8 {
        const trimmed_endpoint = trimLeadingSlash(endpoint_raw);
        const needs_sep = if (self.server_url.len == 0 or self.server_url[self.server_url.len - 1] == '/') "" else "/";
        return std.fmt.allocPrint(self.allocator, "{s}{s}{s}", .{ self.server_url, needs_sep, trimmed_endpoint });
    }

    fn sendPayloadRequest(self: *Client, endpoint: []const u8, payload: []const u8) !void {
        const payload_hex = try hex.encodePrefixedLower(self.allocator, payload);
        defer self.allocator.free(payload_hex);

        const request = PayloadEnvelope{ .payload = payload_hex };
        try self.sendJson(endpoint, request);
    }

    fn sendJson(self: *Client, endpoint: []const u8, body: anytype) !void {
        const serialized = try std.json.Stringify.valueAlloc(self.allocator, body, .{});
        defer self.allocator.free(serialized);

        var response = try self.postJson(endpoint, serialized);
        defer response.deinit(self.allocator);

        try ensureSuccessStatus(response.status);
    }
};

fn determineServerUrl(allocator: Allocator) ![]u8 {
    const env_value = std.process.getEnvVarOwned(allocator, "ROLLUP_HTTP_SERVER_URL") catch |err| switch (err) {
        error.EnvironmentVariableNotFound => return try allocator.dupe(u8, default_server_url),
        else => return err,
    };
    return env_value;
}

fn statusString(status: Status) []const u8 {
    return switch (status) {
        .accept => "accept",
        .reject => "reject",
    };
}

fn trimLeadingSlash(endpoint: []const u8) []const u8 {
    if (endpoint.len == 0) return endpoint;
    if (endpoint[0] == '/') return endpoint[1..];
    return endpoint;
}

fn decodePayload(allocator: Allocator, payload_hex: []const u8) ![]u8 {
    if (payload_hex.len == 0) return allocator.alloc(u8, 0);
    if (!std.mem.startsWith(u8, payload_hex, "0x")) return error.InvalidHexPayload;
    const hex_body = payload_hex[2..];
    if ((hex_body.len & 1) != 0) return error.InvalidHexPayload;
    const byte_len = hex_body.len / 2;
    const bytes = try allocator.alloc(u8, byte_len);
    errdefer allocator.free(bytes);
    if (byte_len == 0) return bytes;
    _ = try std.fmt.hexToBytes(bytes, hex_body);
    return bytes;
}

pub const FinishOutcome = union(enum) {
    no_request,
    advance_state: AdvanceRequest,
    inspect_state: InspectRequest,

    pub fn deinit(self: *FinishOutcome, allocator: Allocator) void {
        switch (self.*) {
            .no_request => {},
            .advance_state => |*advance| advance.deinit(allocator),
            .inspect_state => |*inspect| inspect.deinit(allocator),
        }
    }
};

pub const AdvanceRequest = struct {
    metadata: Metadata,
    payload: []u8,

    pub fn deinit(self: *AdvanceRequest, allocator: Allocator) void {
        allocator.free(self.payload);
    }
};

pub const InspectRequest = struct {
    payload: []u8,

    pub fn deinit(self: *InspectRequest, allocator: Allocator) void {
        allocator.free(self.payload);
    }
};

pub const Metadata = struct {
    msg_sender: eth.Address,
    epoch_index: u64,
    input_index: u64,
    block_number: u64,
    timestamp: u64,

    fn fromValue(value: std.json.Value) !Metadata {
        const obj = try expectObject(value);
        const msg_sender = try expectStringField(obj, "msg_sender");
        return .{
            .msg_sender = try eth.address_to_bytes(msg_sender),
            .epoch_index = try expectU64Field(obj, "epoch_index"),
            .input_index = try expectU64Field(obj, "input_index"),
            .block_number = try expectU64Field(obj, "block_number"),
            .timestamp = try expectU64Field(obj, "timestamp"),
        };
    }
};

const FinishPayload = struct {
    status: []const u8,
};

const PayloadEnvelope = struct {
    payload: []const u8,
};

const HttpResponse = struct {
    status: std.http.Status,
    body: []u8,

    fn deinit(self: *HttpResponse, allocator: Allocator) void {
        allocator.free(self.body);
    }
};

const FinishEnvelope = struct {
    request_type: []const u8,
    data: std.json.Value,
};

const RequestType = enum { advance_state, inspect_state };

const VoucherEnvelope = struct {
    destination: []const u8,
    payload: []const u8,
};

fn parseAdvanceRequest(allocator: Allocator, value: std.json.Value) !AdvanceRequest {
    const obj = try expectObject(value);
    const metadata_value = try getObjectField(obj, "metadata");
    const payload_value = try getObjectField(obj, "payload");

    return .{
        .metadata = try Metadata.fromValue(metadata_value),
        .payload = try decodePayloadFromValue(allocator, payload_value),
    };
}

fn parseInspectRequest(allocator: Allocator, value: std.json.Value) !InspectRequest {
    const obj = try expectObject(value);
    const payload_value = try getObjectField(obj, "payload");

    return .{
        .payload = try decodePayloadFromValue(allocator, payload_value),
    };
}

fn decodePayloadFromValue(allocator: Allocator, value: std.json.Value) ![]u8 {
    const payload_str = try valueAsString(value);
    return decodePayload(allocator, payload_str);
}

fn expectObject(value: std.json.Value) !std.json.ObjectMap {
    return switch (value) {
        .object => |obj| obj,
        else => error.ExpectedObject,
    };
}

fn getObjectField(obj: std.json.ObjectMap, name: []const u8) !std.json.Value {
    return obj.get(name) orelse error.MissingField;
}

fn valueAsString(value: std.json.Value) ![]const u8 {
    return switch (value) {
        .string => |s| s,
        else => error.ExpectedString,
    };
}

fn expectStringField(obj: std.json.ObjectMap, name: []const u8) ![]const u8 {
    const value = try getObjectField(obj, name);
    return valueAsString(value);
}

fn expectU64Field(obj: std.json.ObjectMap, name: []const u8) !u64 {
    const value = try getObjectField(obj, name);
    return valueToU64(value);
}

fn valueToU64(value: std.json.Value) !u64 {
    return switch (value) {
        .integer => |i| {
            if (i < 0) return error.InvalidInteger;
            return @as(u64, @intCast(i));
        },
        .number_string => |s| parseDecimalU64(s),
        .string => |s| parseDecimalU64(s),
        else => error.InvalidInteger,
    };
}

fn parseDecimalU64(s: []const u8) !u64 {
    return std.fmt.parseInt(u64, s, 10) catch return error.InvalidInteger;
}

fn ensureSuccessStatus(status: std.http.Status) !void {
    return switch (status) {
        .ok, .accepted, .created, .no_content => {},
        else => error.UnexpectedStatus,
    };
}
