return {
  users = {
    {
      id = 1,
      name = "Alice",
      email = "alice@example.com",
      tags = {"developer", "admin"},
      metadata = {
        created = 1234567890,
        lastLogin = 1234567900,
        settings = {
          theme = "dark",
          notifications = true
        }
      }
    },
    {
      id = 2,
      name = "Bob",
      email = "bob@example.com",
      tags = {"user"},
      metadata = {
        created = 1234567899,
        settings = {
          theme = "light",
          notifications = false
        }
      }
    }
  },
  config = {
    version = "1.0.0",
    enabled = true,
    maxUsers = 100,
    features = {
      darkMode = true,
      analytics = false
    }
  },
  nodes = {
    {
      id = "node1",
      type = "root",
      children = {"node2", "node3"},
      data = {
        value = 42
      }
    },
    {
      id = "node2",
      type = "leaf",
      children = {},
      data = {
        value = 10
      }
    }
  }
}
