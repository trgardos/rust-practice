// Main JavaScript for Rust Learning Platform

// Utility function for showing notifications
function showNotification(message, type = 'info') {
    console.log(`[${type.toUpperCase()}] ${message}`);
    // We'll implement toast notifications in a later stage
}

// Initialize page
document.addEventListener('DOMContentLoaded', () => {
    console.log('Rust Learning Platform initialized');

    // Add any initial page setup here
});

// Utility for making API calls (for future stages)
async function apiCall(endpoint, method = 'GET', data = null) {
    const options = {
        method,
        headers: {
            'Content-Type': 'application/json',
        },
    };

    if (data) {
        options.body = JSON.stringify(data);
    }

    try {
        const response = await fetch(endpoint, options);
        return await response.json();
    } catch (error) {
        console.error('API call failed:', error);
        throw error;
    }
}
