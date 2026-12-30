# Electric Den https://github.com/bboxy450/bboxy450-den
# Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
import json
class Eden:
    def __init__(self):
        self.subscriptions = json.loads(_subscriptions)
        self.requests = []
    def dispatch(self, source):
        self.requests.append({"task": source})
    def emit(self, event, id, payload):
        self.requests.append({"delivery": {"event":event, "id":id, "payload":payload}})
eden = Eden()
