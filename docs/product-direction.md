# Thoughts on Product Direction

## Authentication and Secret URLs

For a print server to have any secure user-level accounting or capabilities,
it needs reliable authentication, from which authorization can follow.
Authentication is difficult to achieve reliably over base IPP. The
authentication method that I'm looking at pursuing is secret URLs.

Secret URLs provide a way to admit an authentication token using a method
that's effectively out of band, but it can be achieved using stock protocols
methodology. This involves putting a token in the printer's URI when it's added
to the device, moderating printer discovery so that printers are not added
without a token, and constraining communication to avoid exposing tokens.

Many special benefits are afforded by secret URLs, due to the fact that they
enable every request to be authenticated. If we also enforce that each device
has its own secret URL, the server can identify both the user and device from
the first IPP message. IPP messages can be tailored and rewritten according to
the preferences, policies, access levels, and behaviors of the user and device.

Some constraints are applied by this approach as well:
- The server must exclusively use the IPPS protocol, otherwise tokens would
  be leaked.
- The token must go in the path section of the printer URI, because some client
  behavior would expose the token if it were part of the hostname.
- There are no methods to securely advertise secret URLs to clients, so all
  printers must be manually provisioned on client devices.
- The server must aggressively rewrite and sanitize requests and responses that
  would expose the token.

The cost of the constraints is far outweighed by the benefits of total
authentication, which secret URLs allow. Here are some ideas as to the benefits:
- Printer status messages as indicated by the server can be used to communicate
  statuses which are keyed specifically by the printer and user.
- The URL in the `printer-more-info` attribute can be pre-authenticated for
  the user.
- Communication with specific client devices can be tailored to work around
  quirks and errors in specific implementations.
- User permission enforcement can be simplified by controlling what printer
  capabilities are advertised to the client device.

## Extreme Compatibility

If a print server is smart enough, fluent in IPP, and it sits as the only
gateway to a given printer, the opportunity exists for it to enhance device and
client compatibility by simulating standard conformance. In doing so it can make
up for the gaps in implementations. This can be done both for IPP devices whose
implementations are incorrect and for those which wholly lack conformance to
certain standards.

Consider the simple case of a printer which illegally places named attributes
inside of an IPP collection value. This can cause compatibility issues with
client devices which expect full conformance. A print server could rewrite such
a malformed message in flight such that the client device sees a well-formed
message.

A print server could also emulate IPP operations that a printer does not
natively support. If a printer only supports IPP v1.1, the print server could
emulate the multi-document job operations, holding documents upstream until
the job is finished. `Pause-Printer` can be achieved upstream by rejecting
jobs at the server, and `Cancel-Jobs` is equivalent to a set of `Cancel-Job`
operations. Conformance to later IPP specs through emulation at the print server
is possible.

Partial emulated IPP Everywhere support is possible as well. Due to secret URLs,
the discovery requirements cannot be met, but the compatibility requirements
(IPP version, document formats, IPP features) can be. An advanced print server
could convert between document formats to increase reliability and compatibility
for printers. For example, if a printer supports the PWG Raster format but
not PDF, the print server could rasterize the document and rewrite the request
and job data. Additionally, if a printer advertised support for a certain PDF
version but consistently failed to properly handle jobs containing documents of
that format, the print server could downgrade the PDF while retaining the same
final image and rewrite the job.

Such document format conversions would ideally be handled in a sandboxed
environment. Formats like PostScript and GhostScript have been known to be
consistent security attack surfaces for printers, given their programmatic
nature. WebAssembly presents a viable option for sandboxing such converters
for several reasons. Firstly, it removes the requirement for the converter to
be written in the same language as the print server, without also requiring
the converter to run in a separate process. Secondly, WebAssembly is generally
considered to be a highly secure platform (used even by browsers), allowing
engineers to significantly restrict the API available to the code being run.
Thirdly, WebAssembly runtimes make it easy to restrict the CPU, memory, and
network resources allocated to the target, easily mitigating Denial-Of-Service
attacks.

## Virtual Queues over Heterogeneous Printers

A common problem with current state-of-the-art virtual queues, whether
hold-and-release style or just load-balancing, is that the queue is poorly
executed if the machines are not identical. Some queues simply will not
allow heterogeneous machines, others will route jobs irrespective of printer
capability, and still others will allow jobs to be forwarded to printers in an
incompatible or malformed way.

If a print server is fluent enough in IPP, is capable of buffering and rewriting
jobs, and can already articulate the capabilities and status of a given printer,
at least three well-formed policies for heterogeneous pools are available.

The first policy, perhaps dubbed "permissive union", is to simply advertise the
logical union of all the features available to any printer in the queue. While
this would result in the largest feature-set advertised of the three strategies,
this would allow a user to submit a job requiring features borrowed from two or
more printers, which cannot be satisfied by a single printer. Such jobs would
have to be downgraded or rejected, according to a configured rule set.

The second policy, perhaps dubbed "true union", is to advertise the widest
feature-set supported by any one printer. This removes the possibility of jobs
being submitted which cannot be executed by any real printer in the queue, but
could potentially also eliminate some feature configurations from the supported
set which are actually executable. Jobs are then load-balanced between the set
of machines which support the features they require.

The third policy, perhaps dubbed "intersection", is to advertise the logical
intersection of the printers in the queue. Feature support is sacrificed to then
guarantee that each job is routable to any printer in the queue. This allows for
the most efficient load balancing of the three policies.

The result of job routing can be reported to the user in the status line of the
job, indicating which printer it was sent to.

To support such routing, the print server must support late binding of jobs.
This means it must be capable of accepting jobs knowing only the feature-set
it will accept, as opposed to knowing which printer it will send the job to.
Late-binding also requires that jobs are accepted in a widely-compatible format,
such as PDF, and then potentially converted en-route to the destination printer.

Late binding incidentally allows a new set of additional features for print
queues, such as:
- Failover mid-job: detecting where a printer fails in a job and resuming from
  that point on another printer.
- Fan-out: sending one job to be printed simultaneously by any number of
  printers.
- Splitting: dividing one job across some number of printers.

## Print Accounting

An IPP-fluent, absolute-gateway print server utilizing total authentication
can easily handle print accounting and accounting-based policy. All jobs pass
through the print server, thus all jobs can be accounted for. The print server
is also not required to trust the IPP attributes of a job for page accounting
if it can parse and inspect the document format. Jobs can be rejected with a
user-specific status message. Policy can be configured with a rule-engine. Such
a print server also permits rules which can either reject a matching job or
rewrite it to be compliant, changing job attributes (such as duplex, color vs
black and white, etc.) or rerouting the job to a different printer.
